//! Shared, in-memory TTC extraction for the desktop and mobile launchers.
use ttf_parser::Face;

// TTC offsets are absolute, and shared tables can precede the face directory.
// Rebase each table, retain 4-byte alignment and update head.checkSumAdjustment.
pub(super) fn standalone(face: &Face<'_>) -> Option<Vec<u8>> {
    let raw = face.raw_face();
    let n = raw.table_records.len();
    if !(1..4096).contains(&n) {
        return None;
    }
    let mut out = Vec::new();
    let cff = raw
        .table_records
        .into_iter()
        .any(|t| matches!(&t.tag.to_bytes(), b"CFF " | b"CFF2"));
    out.extend_from_slice(if cff { b"OTTO" } else { b"\0\x01\0\0" });
    let power = n.ilog2() as u16;
    let range = 16u16 << power;
    for field in [n, range, power, n * 16 - range] {
        out.extend_from_slice(&field.to_be_bytes());
    }
    out.resize(12 + n as usize * 16, 0);
    let mut adjustment = None;
    for (i, record) in raw.table_records.into_iter().enumerate() {
        let offset = out.len();
        let entry = &mut out[12 + 16 * i..][..16];
        entry[..4].copy_from_slice(&record.tag.to_bytes());
        entry[4..8].copy_from_slice(&record.check_sum.to_be_bytes());
        entry[8..12].copy_from_slice(&u32::try_from(offset).ok()?.to_be_bytes());
        entry[12..].copy_from_slice(&record.length.to_be_bytes());
        out.extend_from_slice(raw.table(record.tag)?);
        if record.tag.to_bytes() == *b"head" {
            out.get_mut(offset + 8..offset + 12)?.fill(0);
            adjustment = Some(offset + 8);
        }
        out.resize(out.len().next_multiple_of(4), 0);
    }
    let adj = adjustment?;
    let checksum = out.chunks_exact(4).fold(0u32, |acc, word| {
        acc.wrapping_add(u32::from_be_bytes(word.try_into().unwrap()))
    });
    out[adj..adj + 4].copy_from_slice(&0xB1B0_AFBAu32.wrapping_sub(checksum).to_be_bytes());
    Some(out)
}
