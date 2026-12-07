#!/usr/bin/env python3
"""
widget-rs 插件市场索引与分发包自动质检脚本（零第三方依赖）

校验项：
1. marketplace.json 语法合法、格式规范（支持顶层数组或 {"plugins": [...]}）、无重复 ID。
2. 每个插件的 id、语义化版本、HTTPS 下载地址、64 位 SHA-256、体积等字段合法。
3. 优先匹配仓库本地 marketplace/packages/<filename>（适配新 PR 尚未合入 main 的场景），
   否则流式下载 download_url / mirror_urls，校验文件大小与 SHA-256。
4. 防 Zip-Slip、符号链接、条目数（<= 1000）与解压总大小（<= 50 MB）安全校验。
5. 校验压缩包内 manifest.json（或兼容清单）ID/版本一致、入口文件非空且不含 config.json。
6. 若环境存在 node，对 JS 入口执行 `node --check` 静态语法检查。
"""

from __future__ import annotations

import argparse
import hashlib
import io
import json
import os
import posixpath
import re
import shutil
import stat
import subprocess
import sys
import tempfile
import urllib.error
import urllib.parse
import urllib.request
import zipfile
from pathlib import Path

ID_PATTERN = re.compile(r"^[a-zA-Z0-9_-]{1,64}$")
SEMVER_PATTERN = re.compile(
    r"^[vV]?(0|[1-9]\d*)\.(0|[1-9]\d*)(?:\.(0|[1-9]\d*))?"
    r"(?:-[0-9A-Za-z-]+(?:\.[0-9A-Za-z-]+)*)?"
    r"(?:\+[0-9A-Za-z-]+(?:\.[0-9A-Za-z-]+)*)?$"
)
SHA256_PATTERN = re.compile(r"^[0-9a-fA-F]{64}$")

MAX_DOWNLOAD_BYTES = 20 * 1024 * 1024
MAX_EXTRACTED_FILES = 1000
MAX_EXTRACTED_BYTES = 50 * 1024 * 1024
MANIFEST_NAMES = ("manifest.json", "widget.json", "gpui-shell.json")


def configure_stdio() -> None:
    for stream in (sys.stdout, sys.stderr):
        if hasattr(stream, "reconfigure"):
            try:
                stream.reconfigure(encoding="utf-8", errors="replace")
            except Exception:
                pass


def normalize_version(version: str) -> str:
    raw = version.strip().lstrip("vV")
    parts = raw.split("-", 1)
    core = parts[0]
    if core.count(".") == 1:
        core = f"{core}.0"
    return f"{core}-{parts[1]}" if len(parts) > 1 else core


def load_marketplace_entries(index_path: Path) -> list[dict]:
    if not index_path.is_file():
        raise ValueError(f"索引文件不存在: {index_path}")
    raw = index_path.read_text(encoding="utf-8")
    data = json.loads(raw)
    if isinstance(data, dict) and isinstance(data.get("plugins"), list):
        return data["plugins"]
    if isinstance(data, list):
        return data
    raise ValueError("marketplace.json 顶层必须是 JSON 数组或包含 plugins 数组的对象")


def resolve_local_package(repo_root: Path, urls: list[str]) -> Path | None:
    packages_dir = (repo_root / "marketplace" / "packages").resolve()
    for url in urls:
        parsed = urllib.parse.urlparse(url)
        path_part = parsed.path or ""
        if "/marketplace/packages/" in path_part:
            filename = posixpath.basename(path_part)
            if filename:
                candidate = (packages_dir / filename).resolve()
                if candidate.parent == packages_dir and candidate.is_file():
                    return candidate
    return None


def fetch_remote_bytes(urls: list[str]) -> bytes:
    errors: list[str] = []
    headers = {"User-Agent": "widget-rs-marketplace-ci/1.0"}
    for url in urls:
        req = urllib.request.Request(url, headers=headers)
        try:
            with urllib.request.urlopen(req, timeout=30) as resp:
                buf = io.BytesIO()
                total = 0
                while True:
                    chunk = resp.read(64 * 1024)
                    if not chunk:
                        break
                    total += len(chunk)
                    if total > MAX_DOWNLOAD_BYTES:
                        raise ValueError(
                            f"压缩包体积超过限制 ({MAX_DOWNLOAD_BYTES // (1024 * 1024)} MB)"
                        )
                    buf.write(chunk)
                return buf.getvalue()
        except (urllib.error.URLError, TimeoutError, ValueError) as exc:
            errors.append(f"{url}: {exc}")
    raise ValueError("所有下载源均失败: " + " | ".join(errors))


def validate_zip_and_extract_manifest(
    zip_bytes: bytes, plugin_id: str, expected_version: str
) -> tuple[str, str]:
    with zipfile.ZipFile(io.BytesIO(zip_bytes), "r") as zf:
        infos = zf.infolist()
        if not infos:
            raise ValueError("压缩包为空")
        if len(infos) > MAX_EXTRACTED_FILES:
            raise ValueError(f"压缩包条目数超过限制 ({MAX_EXTRACTED_FILES})")

        total_uncompressed = 0
        normalized_files: dict[str, bytes] = {}
        first_components: set[str] = set()

        for info in infos:
            raw_name = info.filename
            if "\\" in raw_name or raw_name.startswith("/"):
                raise ValueError(f"压缩包包含非法路径分隔符或绝对路径: {raw_name}")
            if stat.S_ISLNK(info.external_attr >> 16):
                raise ValueError(f"压缩包包含禁止的符号链接: {raw_name}")

            clean = posixpath.normpath(raw_name)
            if clean in ("", ".") or clean.startswith("../") or clean == ".." or "/../" in clean:
                if not info.is_dir():
                    raise ValueError(f"压缩包包含越界路径: {raw_name}")
                continue
            if info.is_dir():
                continue

            total_uncompressed += info.file_size
            if total_uncompressed > MAX_EXTRACTED_BYTES:
                raise ValueError("压缩包声明解压总大小超过 50 MB 限制")

            data = zf.read(info.filename)
            if len(data) > MAX_EXTRACTED_BYTES:
                raise ValueError(f"单个文件体积异常: {raw_name}")

            normalized_files[clean] = data
            first_components.add(clean.split("/", 1)[0])

        # 若所有文件包在同一个单层子目录中且内含清单，自动剥离该前缀
        if len(first_components) == 1:
            only_root = next(iter(first_components))
            nested_prefix = f"{only_root}/"
            if any(f"{nested_prefix}{m}" in normalized_files for m in MANIFEST_NAMES):
                normalized_files = {
                    (k[len(nested_prefix) :] if k.startswith(nested_prefix) else k): v
                    for k, v in normalized_files.items()
                }

        if "config.json" in normalized_files:
            raise ValueError("压缩包禁止包含用户私有 config.json（请改为 config.example.json）")

        manifest_bytes = None
        manifest_name = None
        for candidate in MANIFEST_NAMES:
            if candidate in normalized_files:
                manifest_bytes = normalized_files[candidate]
                manifest_name = candidate
                break
        if manifest_bytes is None or manifest_name is None:
            raise ValueError("压缩包根目录缺少 manifest.json / widget.json / gpui-shell.json")

        manifest = json.loads(manifest_bytes.decode("utf-8"))
        if not isinstance(manifest, dict):
            raise ValueError(f"{manifest_name} 必须是 JSON 对象")

        if manifest.get("id") != plugin_id:
            raise ValueError(
                f"{manifest_name} 中的 id ({manifest.get('id')!r}) 与索引 ({plugin_id!r}) 不一致"
            )

        manifest_ver = str(manifest.get("version") or "").strip()
        if manifest_ver and normalize_version(manifest_ver) != normalize_version(expected_version):
            raise ValueError(
                f"{manifest_name} 中的 version ({manifest_ver}) 与索引 ({expected_version}) 不一致"
            )

        entry_rel = str(manifest.get("entry") or manifest.get("main") or "main.js").strip()
        entry_rel = entry_rel.lstrip("./")
        if entry_rel not in normalized_files:
            raise ValueError(f"压缩包缺少清单声明的入口脚本: {entry_rel}")

        entry_bytes = normalized_files[entry_rel]
        if not entry_bytes.strip():
            raise ValueError(f"入口脚本 {entry_rel} 内容为空")

        return entry_rel, entry_bytes.decode("utf-8")


def run_node_syntax_check(entry_code: str, plugin_id: str) -> None:
    node_exe = shutil.which("node")
    if not node_exe:
        return
    with tempfile.NamedTemporaryFile(
        mode="w",
        encoding="utf-8",
        suffix=".mjs",
        prefix=f"verify_{plugin_id}_",
        delete=False,
    ) as tmp:
        tmp.write(entry_code)
        tmp_path = tmp.name

    try:
        proc = subprocess.run(
            [node_exe, "--check", tmp_path],
            capture_output=True,
            text=True,
            encoding="utf-8",
            errors="replace",
            timeout=15,
        )
        if proc.returncode != 0:
            detail = (proc.stderr or proc.stdout).strip()
            raise ValueError(f"JS 语法检查未通过 (node --check): {detail}")
    finally:
        try:
            os.remove(tmp_path)
        except OSError:
            pass


def validate_entry(
    item: dict, repo_root: Path, offline: bool, seen_ids: set[str]
) -> str:
    if not isinstance(item, dict):
        raise ValueError("插件条目必须是 JSON 对象")

    plugin_id = item.get("id")
    if not isinstance(plugin_id, str) or not ID_PATTERN.match(plugin_id) or ".." in plugin_id:
        raise ValueError(f"非法插件 ID: {plugin_id!r}")
    if plugin_id in seen_ids:
        raise ValueError(f"重复的插件 ID: {plugin_id}")
    seen_ids.add(plugin_id)

    for required_str in ("name", "author", "description", "version", "download_url"):
        val = item.get(required_str)
        if not isinstance(val, str) or not val.strip():
            raise ValueError(f"[{plugin_id}] 缺少或为空的非空字符串字段: {required_str}")

    version = item["version"].strip()
    if not SEMVER_PATTERN.match(version):
        raise ValueError(f"[{plugin_id}] version 不符合语义化版本规范: {version!r}")

    min_ver = item.get("min_app_version")
    if min_ver is not None:
        if not isinstance(min_ver, str) or not SEMVER_PATTERN.match(min_ver.strip()):
            raise ValueError(f"[{plugin_id}] min_app_version 不符合语义化版本规范: {min_ver!r}")

    download_url = item["download_url"].strip()
    mirror_urls = item.get("mirror_urls") or []
    if not isinstance(mirror_urls, list) or any(not isinstance(u, str) for u in mirror_urls):
        raise ValueError(f"[{plugin_id}] mirror_urls 必须是字符串数组")

    all_urls = [download_url, *[u.strip() for u in mirror_urls if u.strip()]]
    for u in all_urls:
        if not u.startswith("https://"):
            raise ValueError(f"[{plugin_id}] 下载地址必须使用 HTTPS: {u}")

    sha256_expected = item.get("sha256")
    if not isinstance(sha256_expected, str) or not SHA256_PATTERN.match(sha256_expected.strip()):
        raise ValueError(f"[{plugin_id}] sha256 必须是 64 位十六进制字符串: {sha256_expected!r}")
    sha256_expected = sha256_expected.strip().lower()

    size_expected = item.get("size_bytes")
    if not isinstance(size_expected, int) or isinstance(size_expected, bool) or size_expected <= 0:
        raise ValueError(f"[{plugin_id}] size_bytes 必须是正整数: {size_expected!r}")

    local_pkg = resolve_local_package(repo_root, all_urls)
    if local_pkg is not None:
        zip_bytes = local_pkg.read_bytes()
        source_desc = f"local:{local_pkg.relative_to(repo_root).as_posix()}"
    elif offline:
        return f"[SKIP] {plugin_id} v{version} (offline 模式，跳过远端下载)"
    else:
        zip_bytes = fetch_remote_bytes(all_urls)
        source_desc = "remote"

    if len(zip_bytes) != size_expected:
        raise ValueError(
            f"[{plugin_id}] 包大小不匹配：索引声明 {size_expected} bytes，实际 {len(zip_bytes)} bytes"
        )

    actual_sha256 = hashlib.sha256(zip_bytes).hexdigest().lower()
    if actual_sha256 != sha256_expected:
        raise ValueError(
            f"[{plugin_id}] SHA-256 不匹配：索引声明 {sha256_expected}，实际 {actual_sha256}"
        )

    entry_rel, entry_code = validate_zip_and_extract_manifest(zip_bytes, plugin_id, version)
    run_node_syntax_check(entry_code, plugin_id)
    return f"[PASS] {plugin_id} v{version} ({source_desc}, {len(zip_bytes)} bytes, entry={entry_rel})"


def main() -> int:
    configure_stdio()
    parser = argparse.ArgumentParser(description="校验 widget-rs 插件市场索引与压缩包")
    parser.add_argument(
        "--index",
        default="marketplace/marketplace.json",
        help="marketplace.json 路径（默认 marketplace/marketplace.json）",
    )
    parser.add_argument(
        "--offline",
        action="store_true",
        help="离线模式：仅校验本地包，跳过远端网络拉取",
    )
    args = parser.parse_args()

    repo_root = Path(__file__).resolve().parent.parent
    index_path = Path(args.index)
    if not index_path.is_absolute():
        index_path = (repo_root / index_path).resolve()

    try:
        entries = load_marketplace_entries(index_path)
    except Exception as exc:
        print(f"[FAIL] 读取索引失败: {exc}", file=sys.stderr)
        return 1

    if not entries:
        print("[WARN] marketplace.json 当前为空列表")
        return 0

    seen_ids: set[str] = set()
    failures: list[str] = []
    for idx, item in enumerate(entries):
        try:
            msg = validate_entry(item, repo_root, args.offline, seen_ids)
            print(msg)
        except Exception as exc:
            err = f"[FAIL] 第 {idx + 1} 项校验失败: {exc}"
            print(err, file=sys.stderr)
            failures.append(err)

    if failures:
        print(f"\n市场质检未通过：共 {len(failures)} 项失败", file=sys.stderr)
        return 1

    print(f"\n市场质检全部通过：共校验 {len(entries)} 个插件")
    return 0


if __name__ == "__main__":
    sys.exit(main())
