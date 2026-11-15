#![allow(non_camel_case_types, non_snake_case, non_upper_case_globals)]

#[cfg(target_os = "windows")]
include!("./bindings_windows.rs");
#[cfg(target_os = "linux")]
include!("./bindings_linux.rs");
#[cfg(target_os = "macos")]
include!("./bindings_macos.rs");

unsafe extern "C" {
  pub fn SetLastError(dwErrCode: u32);
}
unsafe extern "C" {
  pub fn GetLastError() -> u32;
}

#[test]
fn test_w3x() {
  use std::ffi::*;
  use std::ptr;

  #[cfg(not(target_os = "windows"))]
  let path = CString::new("../../samples/test_tft.w3x").unwrap();
  #[cfg(target_os = "windows")]
  let path: Vec<_> = {
    "../../samples/test_tft.w3x"
      .as_bytes()
      .iter()
      .cloned()
      .map(u16::from)
      .chain(std::iter::once(0))
      .collect()
  };

  let file = CString::new("war3map.j").unwrap();
  unsafe {
    let mut handle: HANDLE = ptr::null_mut();
    let ok = SFileOpenArchive(
      path.as_ptr(),
      0,
      MPQ_OPEN_NO_LISTFILE | MPQ_OPEN_NO_ATTRIBUTES,
      &mut handle as *mut HANDLE,
    );

    assert!(ok);

    let mut file_handle: HANDLE = ptr::null_mut();
    let ok = SFileOpenFileEx(handle, file.as_ptr(), 0, &mut file_handle as *mut HANDLE);
    assert!(ok);

    let mut size_high: DWORD = 0;
    let size = SFileGetFileSize(file_handle, &mut size_high as *mut DWORD);
    assert!(ok);

    println!("file size = {}", size);

    let mut buf = vec![0u8; size as usize];

    let mut read: DWORD = 0;
    let ok = SFileReadFile(
      file_handle,
      buf.as_mut_ptr().cast(),
      size,
      &mut read as *mut DWORD,
      ptr::null_mut(),
    );
    assert!(ok);

    println!("read size = {}", read);

    // Same fixture skew as the stormlib crate's test_read: the .w3x stores
    // war3map.j with CRLF line endings while the reference file on disk
    // has LF, so normalize before comparing (fixture skew, not a read error).
    let got = String::from_utf8(buf).unwrap().replace("\r\n", "\n");
    let want = String::from_utf8(std::fs::read("../../samples/war3map.j").unwrap()).unwrap();
    assert_eq!(got, want);

    assert!(SFileCloseFile(file_handle));

    assert!(SFileCloseArchive(handle));
  }
}
