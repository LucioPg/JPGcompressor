#[cfg(target_os = "windows")]
extern crate winres;

#[cfg(target_os = "windows")]
fn main() {
    let mut res = winres::WindowsResource::new();

    // Simple manifest without unsupported elements
    res.set_manifest(r#"
<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
  <trustInfo xmlns="urn:schemas-microsoft-com:asm.v3">
    <security>
      <requestedPrivileges>
        <requestedExecutionLevel level="asInvoker" uiAccess="false"/>
      </requestedPrivileges>
    </security>
  </trustInfo>
</assembly>
"#);

    // Set basic metadata
    res.set("LegalCopyright", "© 2024 LucioPg");
    res.set("CompanyName", "LucioPg");
    res.set("ProductName", "JPGcompressor");
    res.set("FileDescription", "JPEG Compressor - Optimize JPEG images without quality loss");
    res.set("OriginalFilename", "JPGcompressor.exe");

    // Add icon
    res.set_icon("icons/app.ico");

    res.compile().unwrap();
}

#[cfg(not(target_os = "windows"))]
fn main() {
    // Nothing to do on non-Windows platforms
}