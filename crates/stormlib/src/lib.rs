//! Safe, high-level wrapper over the `stormlib-sys` StormLib bindings.
//!
//! The archive types in this crate own their C handles and close them on
//! drop. Read/write MPQ archive operations are exposed:
//! open, create, add_file, compact, and file reads.

use std::ffi::CString;
use std::marker::PhantomData;
use std::path::Path;
use std::ptr;
use stormlib_sys::*;

#[macro_use]
mod util;

mod constants;
pub use constants::*;

pub mod error;
use error::*;

/// StormLib defines `GetLastError`/`SetLastError` only on Windows; on other
/// platforms errors are tracked in a thread-local read via `SErrGetLastError`.
/// Provide the missing `GetLastError` symbol so the crate links and runs on
/// non-Windows targets (same shim as `eudplib-stormlib`'s `err_compat`).
#[cfg(not(target_os = "windows"))]
mod err_compat {
  unsafe extern "C" {
    fn SErrGetLastError() -> u32;
  }

  #[unsafe(no_mangle)]
  pub extern "C" fn GetLastError() -> u32 {
    unsafe { SErrGetLastError() }
  }
}

/// MPQ archive
#[derive(Debug)]
pub struct Archive {
  handle: HANDLE,
}

impl Archive {
  /// Opens a MPQ archive
  pub fn open<P: AsRef<Path>>(path: P, flags: OpenArchiveFlags) -> Result<Self> {
    #[cfg(not(target_os = "windows"))]
    let cpath = {
      let pathstr = path.as_ref().to_str().ok_or(StormError::NonUtf8)?;
      CString::new(pathstr)?
    };
    #[cfg(target_os = "windows")]
    let cpath = {
      use widestring::U16CString;
      U16CString::from_os_str(path.as_ref())
        .map_err(|_| StormError::InteriorNul)?
        .into_vec()
    };
    let mut handle: HANDLE = ptr::null_mut();
    unsafe_try_call!(SFileOpenArchive(
      cpath.as_ptr(),
      0,
      flags.bits(),
      &mut handle as *mut HANDLE,
    ));
    Ok(Archive { handle })
  }

  /// Quick check if the file exists within MPQ archive, without opening it
  pub fn has_file(&mut self, path: &str) -> Result<bool> {
    let cpath = CString::new(path)?;
    unsafe {
      let r = SFileHasFile(self.handle, cpath.as_ptr());
      let err = GetLastError();
      if !r && err != ERROR_FILE_NOT_FOUND {
        return Err(From::from(ErrorCode(err)));
      }
      Ok(r)
    }
  }

  /// Creates a MPQ archive
  ///
  /// Write API (P9, Phase 5): ported verbatim from
  /// `src/rust/eudplib-stormlib/src/lib.rs` (plain Rust over
  /// `stormlib_sys::*`; the pyo3 `PyErr` boundary of that crate lives in
  /// its separate `error.rs` and is *not* reused — this crate's own
  /// `error`/`util` modules supply `StormError`/`unsafe_try_call!`).
  pub fn create<P: AsRef<Path>>(path: P, sector_size: u32, file_count: u32) -> Result<Self> {
    #[cfg(not(target_os = "windows"))]
    let cpath = {
      let pathstr = path.as_ref().to_str().ok_or(StormError::NonUtf8)?;
      CString::new(pathstr)?
    };
    #[cfg(target_os = "windows")]
    let cpath = {
      use widestring::U16CString;
      U16CString::from_os_str(path.as_ref())
        .map_err(|_| StormError::InteriorNul)?
        .into_vec()
    };
    let mut handle: HANDLE = ptr::null_mut();
    let mut create_info = SFILE_CREATE_MPQ {
      cbSize: size_of::<SFILE_CREATE_MPQ>() as u32,
      dwMpqVersion: 0,
      pvUserData: ptr::null_mut(),
      cbUserData: 0,
      dwStreamFlags: 0,
      dwFileFlags1: 0,
      dwFileFlags2: 0,
      dwFileFlags3: 0,
      dwAttrFlags: 0,
      dwSectorSize: 1 << (9 + sector_size),
      dwRawChunkSize: 0,
      dwMaxFileCount: file_count,
    };
    unsafe_try_call!(SFileCreateArchive2(
      cpath.as_ptr(),
      &mut create_info,
      &mut handle as *mut HANDLE
    ));
    Ok(Archive { handle })
  }

  /// Adds a file from the filesystem into the archive.
  ///
  /// `replace_existing` selects `MPQ_FILE_REPLACEEXISTING`; the file is
  /// always stored `MPQ_FILE_COMPRESS | MPQ_FILE_ENCRYPTED` with
  /// `MPQ_COMPRESSION_ZLIB` (the flags `savemap._write_output_map` relies
  /// on for byte-identical output).
  pub fn add_file<P: AsRef<Path>>(
    &mut self,
    file_path: P,
    archived_name: &str,
    replace_existing: bool,
  ) -> Result<()> {
    #[cfg(not(target_os = "windows"))]
    let cfile_path = {
      let pathstr = file_path.as_ref().to_str().ok_or(StormError::NonUtf8)?;
      CString::new(pathstr)?
    };
    #[cfg(target_os = "windows")]
    let cfile_path = {
      use widestring::U16CString;
      U16CString::from_os_str(file_path.as_ref())
        .map_err(|_| StormError::InteriorNul)?
        .into_vec()
    };
    let carchived_name = CString::new(archived_name)?;
    let flags = if replace_existing {
      MPQ_FILE_COMPRESS | MPQ_FILE_ENCRYPTED | MPQ_FILE_REPLACEEXISTING
    } else {
      MPQ_FILE_COMPRESS | MPQ_FILE_ENCRYPTED
    };
    unsafe_try_call!(SFileAddFileEx(
      self.handle,
      cfile_path.as_ptr(),
      carchived_name.as_ptr(),
      flags,
      MPQ_COMPRESSION_ZLIB,
      MPQ_COMPRESSION_ZLIB
    ));
    Ok(())
  }

  /// Gets the limit for number of files that can be stored in the MPQ archive.
  pub fn get_max_file_count(&mut self) -> u32 {
    unsafe { SFileGetMaxFileCount(self.handle) }
  }

  /// Changes the limit for number of files that can be stored in the MPQ archive
  pub fn set_max_file_count(&mut self, count: u32) -> Result<()> {
    unsafe_try_call!(SFileSetMaxFileCount(self.handle, count));
    Ok(())
  }

  /// Performs a complete archive rebuild, effectively defragmenting the MPQ archive
  pub fn compact(&mut self) -> Result<()> {
    unsafe_try_call!(SFileCompactArchive(self.handle, ptr::null(), false));
    Ok(())
  }

  /// Sets the locale for subsequently added files (StormLib global).
  pub fn set_file_locale(file_locale: u32) {
    unsafe { SFileSetLocale(file_locale) };
  }

  /// Opens a file from MPQ archive
  pub fn open_file<'a>(&'a mut self, path: &str) -> Result<File<'a>> {
    let mut file_handle: HANDLE = ptr::null_mut();
    let cpath = CString::new(path)?;
    unsafe_try_call!(SFileOpenFileEx(
      self.handle,
      cpath.as_ptr(),
      0,
      &mut file_handle as *mut HANDLE
    ));
    Ok(File {
      file_handle,
      size: None,
      need_reset: false,
      _marker: PhantomData,
    })
  }
}

impl std::ops::Drop for Archive {
  fn drop(&mut self) {
    unsafe {
      SFileCloseArchive(self.handle);
    }
  }
}

/// Opened file
/// A file opened from an archive.
///
/// The lifetime ties the file to the archive it was opened from; the
/// file handle itself is closed on drop and does not keep the archive alive.
#[derive(Debug)]
pub struct File<'a> {
  file_handle: HANDLE,
  size: Option<u64>,
  need_reset: bool,
  _marker: PhantomData<&'a Archive>,
}

impl<'a> File<'a> {
  /// Retrieves a size of the file within archive
  pub fn get_size(&mut self) -> Result<u64> {
    if let Some(size) = self.size {
      Ok(size)
    } else {
      let mut high: DWORD = 0;
      let low = unsafe { SFileGetFileSize(self.file_handle, &mut high as *mut DWORD) };
      if low == SFILE_INVALID_SIZE {
        return Err(From::from(ErrorCode(unsafe { GetLastError() })));
      }
      let high = (high as u64) << 32;
      let size = high | (low as u64);
      self.size = Some(size);
      Ok(size)
    }
  }

  /// Reads all data from the file
  pub fn read_all(&mut self) -> Result<Vec<u8>> {
    if self.need_reset {
      unsafe {
        if SFileSetFilePointer(self.file_handle, 0, ptr::null_mut(), 0) == SFILE_INVALID_SIZE {
          return Err(From::from(ErrorCode(GetLastError())));
        }
      }
    }

    let size = self.get_size()?;
    // SFileReadFile takes a 32-bit size; failing loudly beats silently
    // truncating a file larger than 4 GiB.
    let size_u32 = u32::try_from(size).map_err(|_| StormError::InvalidParameter)?;
    let mut buf = vec![0u8; size as usize];
    let mut read: DWORD = 0;
    self.need_reset = true;
    unsafe_try_call!(SFileReadFile(
      self.file_handle,
      buf.as_mut_ptr().cast(),
      size_u32,
      &mut read as *mut DWORD,
      ptr::null_mut(),
    ));
    if (read as u64) < size {
      buf.truncate(read as usize);
    }
    Ok(buf)
  }
}

impl<'a> std::ops::Drop for File<'a> {
  fn drop(&mut self) {
    unsafe {
      SFileCloseFile(self.file_handle);
    }
  }
}

#[test]
fn test_write_api_p9() {
  // P9: create / add_file / set_file_locale / get+set_max_file_count /
  // compact round-trip through temp files.
  let dir = tempfile::tempdir().unwrap();
  let mpq_path = dir.path().join("eudc_map_p9_test.scx");
  let src_path = dir.path().join("eudc_map_p9_src.bin");
  std::fs::write(&src_path, b"hello mpq").unwrap();

  let mut archive = Archive::create(&mpq_path, 3, 64).unwrap();
  assert!(archive.get_max_file_count() >= 64);
  archive.set_max_file_count(128).unwrap();
  assert_eq!(archive.get_max_file_count(), 128);
  Archive::set_file_locale(0);
  archive
    .add_file(&src_path, "test\\hello.bin", true)
    .unwrap();
  Archive::set_file_locale(0x409);
  archive.compact().unwrap();
  drop(archive);

  let mut reopened = Archive::open(
    &mpq_path,
    OpenArchiveFlags::MPQ_OPEN_NO_LISTFILE | OpenArchiveFlags::MPQ_OPEN_NO_ATTRIBUTES,
  )
  .unwrap();
  let mut f = reopened.open_file("test\\hello.bin").unwrap();
  assert_eq!(f.read_all().unwrap(), b"hello mpq");
  // `dir` is removed on drop, so no manual cleanup is needed.
}

#[test]
fn test_read() {
  let mut archive = Archive::open(
    "../../samples/test_tft.w3x",
    OpenArchiveFlags::MPQ_OPEN_NO_LISTFILE | OpenArchiveFlags::MPQ_OPEN_NO_ATTRIBUTES,
  )
  .unwrap();

  assert!(!archive.has_file("invalid").unwrap());
  assert!(archive.has_file("war3map.j").unwrap());
  let mut f = archive.open_file("war3map.j").unwrap();
  assert_eq!(f.get_size().unwrap(), 14115);
  // The vendored .w3x stores war3map.j with CRLF line endings while the
  // reference file on disk has LF; normalize before comparing (fixture
  // skew, not a read error).
  let got = String::from_utf8(f.read_all().unwrap())
    .unwrap()
    .replace("\r\n", "\n");
  let want = String::from_utf8(std::fs::read("../../samples/war3map.j").unwrap()).unwrap();
  assert_eq!(got, want);
}

#[cfg(target_os = "windows")]
#[test]
fn test_read_unicode() {
  use std::os::windows::ffi::OsStringExt;
  use widestring::U16CString;
  let mut archive = Archive::open(
    OsString::from_wide(
      &U16CString::from_str("../../samples/中文.w3x")
        .unwrap()
        .into_vec(),
    ),
    OpenArchiveFlags::MPQ_OPEN_NO_LISTFILE | OpenArchiveFlags::MPQ_OPEN_NO_ATTRIBUTES,
  )
  .unwrap();
  let mut f = archive.open_file("war3map.j").unwrap();
  assert_eq!(
    f.read_all().unwrap(),
    std::fs::read("../../samples/war3map.j").unwrap()
  );
}

#[cfg(target_os = "macos")]
#[test]
fn test_read_utf8() {
  let mut archive = Archive::open(
    "../../samples/中文.w3x",
    OpenArchiveFlags::MPQ_OPEN_NO_LISTFILE | OpenArchiveFlags::MPQ_OPEN_NO_ATTRIBUTES,
  )
  .unwrap();
  let mut f = archive.open_file("war3map.j").unwrap();
  assert_eq!(
    f.read_all().unwrap(),
    std::fs::read("../../samples/war3map.j").unwrap()
  );
}
