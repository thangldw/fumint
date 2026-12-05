//! With feature `ja`: builds the IPADIC dictionary with Lindera (the same files `lindera-ipadic`
//! would embed) and keeps what Fumint reads. Segmentation needs the trie, costs and character
//! classes; of the word details only part of speech, conjugation and base form are used, so
//! the 32 MB of details (with readings and pronunciations) become a small table:
//!
//! - `fumint-tags.txt`: one line per distinct `pos \t pos1 \t ctype \t cform`
//! - `fumint-entries.bin`: per word id, a little-endian u16 tag line and u32 offset into
//! - `fumint-bases.bin`: base forms, each ended by a NUL byte

use std::error::Error;

fn main() -> Result<(), Box<dyn Error>> {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=ja-dict");
    build()
}

#[cfg(not(feature = "ja"))]
fn build() -> Result<(), Box<dyn Error>> {
    // Without Japanese there is nothing to build.
    Ok(())
}

#[cfg(feature = "ja")]
fn build() -> Result<(), Box<dyn Error>> {
    use lindera_dictionary::assets::{ArchiveLayout, FetchParams, build_embedded_dictionary};
    use std::collections::HashMap;
    use std::path::PathBuf;

    let manifest = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR")?);
    // Lindera reads `metadata.json` and `prebuilt.json` from the working directory.
    std::env::set_current_dir(manifest.join("ja-dict"))?;
    build_embedded_dictionary(
        true,
        FetchParams {
            file_name: "mecab-ipadic-2.7.0-20250920.tar.gz",
            input_dir: "mecab-ipadic-2.7.0-20250920",
            archive_layout: ArchiveLayout::TopDirectory,
            src_subdir: None,
            output_dir: "lindera-ipadic",
            dummy_input: "テスト,0,0,-1000,名詞,固有名詞,一般,*,*,*,*,*,*\n",
            download_urls: &["https://Lindera.dev/mecab-ipadic-2.7.0-20250920.tar.gz"],
            sha256: "a7ba9f645ffe7094e56ae1c4a81d100df8fbb1e28bbe1792622e9728e162db3d",
        },
    )?;
    let dir = PathBuf::from(std::env::var("OUT_DIR")?).join("lindera-ipadic");
    let words = std::fs::read(dir.join("dict.words"))?;
    let index = std::fs::read(dir.join("dict.wordsidx"))?;
    let u32_at = |b: &[u8], i: usize| u32::from_le_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]]);

    let mut tags: HashMap<Vec<u8>, u16> = HashMap::new();
    let mut tag_lines: Vec<u8> = Vec::new();
    let mut bases: HashMap<Vec<u8>, u32> = HashMap::new();
    let mut base_pool: Vec<u8> = Vec::new();
    let mut entries: Vec<u8> = Vec::with_capacity(index.len() / 4 * 6);
    for k in 0..index.len() / 4 {
        let at = u32_at(&index, k * 4) as usize;
        let len = u32_at(&words, at) as usize;
        // pos, pos1, pos2, pos3, ctype, cform, base, reading, pronunciation
        let f: Vec<&[u8]> = words[at + 4..at + 4 + len].split(|b| *b == 0).collect();
        let field = |i: usize| f.get(i).copied().unwrap_or(b"*");
        let tag = [field(0), field(1), field(4), field(5)].join(&b'\t');
        let next = u16::try_from(tags.len())?;
        let t = *tags.entry(tag.clone()).or_insert_with(|| {
            tag_lines.extend_from_slice(&tag);
            tag_lines.push(b'\n');
            next
        });
        let base = field(6).to_vec();
        let pool = u32::try_from(base_pool.len())?;
        let b = *bases.entry(base.clone()).or_insert_with(|| {
            base_pool.extend_from_slice(&base);
            base_pool.push(0);
            pool
        });
        entries.extend_from_slice(&t.to_le_bytes());
        entries.extend_from_slice(&b.to_le_bytes());
    }
    let out = PathBuf::from(std::env::var("OUT_DIR")?);
    std::fs::write(out.join("fumint-tags.txt"), &tag_lines)?;
    std::fs::write(out.join("fumint-entries.bin"), &entries)?;
    std::fs::write(out.join("fumint-bases.bin"), &base_pool)?;
    Ok(())
}
