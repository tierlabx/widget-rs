/// Widget RS 应用的构建脚本
///
/// 在 Windows 平台上，此脚本会编译 `assets/logos/icon.ico` 为 Windows 资源，
/// 以便生成的可执行文件拥有正确的应用程序图标，同时为主线程配置 8 MB 保留栈大小。
fn main() {
    // 对齐 macOS / Linux 默认的 8 MB 栈空间（8388608 字节），解决 gpui-component 0.12 在
    // Windows Debug 模式下 ThemeTokens / Theme::edit 栈帧撑爆 MSVC 默认 1 MB 栈的问题；
    // /STACK 仅扩大虚拟地址保留大小，物理内存按需提交，无常驻内存负担。
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        match std::env::var("CARGO_CFG_TARGET_ENV").as_deref() {
            Ok("msvc") => println!("cargo:rustc-link-arg=/STACK:8388608"),
            Ok("gnu") => println!("cargo:rustc-link-arg=-Wl,--stack,8388608"),
            _ => {}
        }
    }

    #[cfg(windows)]
    {
        println!("cargo:rerun-if-changed=../../assets/logos/icon.ico");
        let mut res = winres::WindowsResource::new();
        // 检查图标文件是否存在，如果存在则将其设置为应用程序图标
        if std::path::Path::new("../../assets/logos/icon.ico").exists() {
            res.set_icon("../../assets/logos/icon.ico");
            if let Err(e) = res.compile() {
                println!("cargo:warning=Failed to compile Windows resources: {}", e);
            }
        }
    }
}
