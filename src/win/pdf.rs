//! PDF pages as pictures, by Windows' own renderer (the one behind Edge's older reader). No code of a document runs.
use crate::gfx::Pixmap;
use std::path::Path;
use windows::core::{Interface, Result, HSTRING};
use windows::Data::Pdf::*;
use windows::Storage::StorageFile;
use windows::Storage::Streams::{DataReader, IRandomAccessStream, InMemoryRandomAccessStream};

pub struct Pdf(PdfDocument);
impl crate::views::suite::reader::Leaves for Pdf {
    /// Width and height of every page, in points.
    fn sizes(&mut self) -> Vec<(f32, f32)> {
        (0..self.0.PageCount().unwrap_or(0)).map(|i| self.0.GetPage(i).and_then(|p| p.Size()).map_or((612., 792.), |s| (s.Width.max(1.), s.Height.max(1.)))).collect()
    }
    fn page(&mut self, i: usize, w: u32) -> Option<Pixmap> { self.draw(i, w) }
}
impl Pdf {
    /// Fails with true when it wants a password.
    pub fn open(p: &Path, pass: &str) -> std::result::Result<Pdf, bool> {
        super::shellio::com();
        let f = (|| -> Result<StorageFile> { StorageFile::GetFileFromPathAsync(&HSTRING::from(p.as_os_str()))?.join() })().map_err(|_| false)?;
        let r = (|| -> Result<PdfDocument> { if pass.is_empty() { PdfDocument::LoadFromFileAsync(&f)?.join() } else { PdfDocument::LoadFromFileWithPasswordAsync(&f, &HSTRING::from(pass))?.join() } })();
        // the code for a wrong password
        r.map(Pdf).map_err(|e| e.code().0 as u32 == 0x8007052B)
    }
    fn draw(&self, i: usize, w: u32) -> Option<Pixmap> {
        (|| -> Result<Option<Pixmap>> {
            let p = self.0.GetPage(i as u32)?;
            let o = PdfPageRenderOptions::new()?;
            o.SetDestinationWidth(w)?;
            let s = InMemoryRandomAccessStream::new()?;
            p.RenderWithOptionsToStreamAsync(&s, &o)?.join()?;
            let n = s.Size()? as u32;
            let rd = DataReader::CreateDataReader(&s.cast::<IRandomAccessStream>()?.GetInputStreamAt(0)?)?;
            rd.LoadAsync(n)?.join()?;
            let mut b = vec![0u8; n as usize];
            rd.ReadBytes(&mut b)?;
            let _ = p.Close();
            Ok(crate::gfx::decode(&b, w.max(400) * 4))
        })().ok().flatten()
    }
}
