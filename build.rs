#[cfg(target_os = "windows")]
extern crate winres;

#[cfg(target_os = "windows")]
fn main() {
    let mut res = winres::WindowsResource::new();
    res.set_icon("icons/app.ico");
    res.set_manifest(r#"
<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
  <assemblyIdentity version="1.0.0.0" processorArchitecture="*" name="JPGcompressor" type="win32"/>
  <description>JPEG Compressor - Optimize JPEG images without quality loss</description>
  <publisher>LucioPg</publisher>
  <trustInfo xmlns="urn:schemas-microsoft-com:asm.v3">
    <security>
      <requestedPrivileges>
        <requestedExecutionLevel level="asInvoker" uiAccess="false"/>
      </requestedPrivileges>
    </security>
  </trustInfo>
</assembly>
"#);

    // Set additional metadata
    res.set("LegalCopyright", "© 2024 LucioPg");
    res.set("CompanyName", "LucioPg");
    res.set("ProductName", "JPGcompressor");
    res.set("FileDescription", "JPEG Compressor - Optimize JPEG images without quality loss");
    res.set("OriginalFilename", "JPGcompressor.exe");
    res.compile().unwrap();
}

#[cfg(not(target_os = "windows"))]
fn main() {
    // Nothing to do on non-Windows platforms
}