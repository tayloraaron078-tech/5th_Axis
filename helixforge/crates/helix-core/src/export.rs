//! Mesh and data files.
use crate::mesh::Mesh;
use crate::vec3::*;

pub fn stl(m: &Mesh) -> Vec<u8> {
    let mut o = vec![0u8; 80];
    o[..10].copy_from_slice(b"HelixForge");
    o.extend((m.t.len() as u32).to_le_bytes());
    for t in &m.t {
        let [a, b, c] = t.map(|i| m.v[i as usize]);
        for p in [unit(cross(sub(b, a), sub(c, a))), a, b, c] {
            for k in p {
                o.extend((k as f32).to_le_bytes());
            }
        }
        o.extend([0, 0]);
    }
    o
}

pub fn obj(m: &Mesh, name: &str) -> String {
    let mut s = format!("# HelixForge {}\no {}\n", crate::APP_VERSION, name.replace(char::is_whitespace, "_"));
    for p in &m.v {
        s += &format!("v {:.5} {:.5} {:.5}\n", p[0], p[1], p[2]);
    }
    for t in &m.t {
        s += &format!("f {} {} {}\n", t[0] + 1, t[1] + 1, t[2] + 1);
    }
    s
}

pub fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

pub fn threemf(m: &Mesh, name: &str) -> Vec<u8> {
    let mut x = format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<model unit=\"millimeter\" xml:lang=\"en-US\" xmlns=\"http://schemas.microsoft.com/3dmanufacturing/core/2015/02\">\n<metadata name=\"Title\">{0}</metadata>\n<metadata name=\"Application\">HelixForge {1}</metadata>\n<resources><object id=\"1\" type=\"model\" name=\"{0}\"><mesh><vertices>\n", xml_escape(name), crate::APP_VERSION);
    for p in &m.v {
        x += &format!("<vertex x=\"{:.5}\" y=\"{:.5}\" z=\"{:.5}\"/>\n", p[0], p[1], p[2]);
    }
    x += "</vertices><triangles>\n";
    for t in &m.t {
        x += &format!("<triangle v1=\"{}\" v2=\"{}\" v3=\"{}\"/>\n", t[0], t[1], t[2]);
    }
    x += "</triangles></mesh></object></resources><build><item objectid=\"1\"/></build></model>\n";
    zip(&[
        ("[Content_Types].xml", b"<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\"><Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/><Default Extension=\"model\" ContentType=\"application/vnd.ms-package.3dmanufacturing-3dmodel+xml\"/></Types>"),
        ("_rels/.rels", b"<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Target=\"/3D/3dmodel.model\" Id=\"rel0\" Type=\"http://schemas.microsoft.com/3dmanufacturing/2013/01/3dmodel\"/></Relationships>"),
        ("3D/3dmodel.model", x.as_bytes()),
    ])
}

pub fn crc32(d: &[u8]) -> u32 {
    let mut c = !0u32;
    for b in d {
        c ^= *b as u32;
        for _ in 0..8 {
            c = if c & 1 == 1 { (c >> 1) ^ 0xEDB8_8320 } else { c >> 1 };
        }
    }
    !c
}

/// Uncompressed zip archive.
pub fn zip(files: &[(&str, &[u8])]) -> Vec<u8> {
    let (mut o, mut dir) = (Vec::new(), Vec::new());
    for (name, data) in files {
        let at = o.len() as u32;
        let mut h = Vec::new();
        for v in [20u16, 0, 0, 0, 0x21] {
            h.extend(v.to_le_bytes()); // version, flags, method, time, date (1980-01-01)
        }
        h.extend(crc32(data).to_le_bytes());
        h.extend((data.len() as u32).to_le_bytes());
        h.extend((data.len() as u32).to_le_bytes());
        h.extend((name.len() as u16).to_le_bytes());
        h.extend(0u16.to_le_bytes());
        o.extend(0x0403_4b50u32.to_le_bytes());
        o.extend(&h);
        o.extend(name.as_bytes());
        o.extend(*data);
        dir.extend(0x0201_4b50u32.to_le_bytes());
        dir.extend(20u16.to_le_bytes());
        dir.extend(&h);
        dir.extend([0u8; 10]); // comment length, disk, attributes
        dir.extend(at.to_le_bytes());
        dir.extend(name.as_bytes());
    }
    let (at, n) = (o.len() as u32, files.len() as u16);
    o.extend(&dir);
    o.extend(0x0605_4b50u32.to_le_bytes());
    o.extend([0u8; 4]);
    o.extend(n.to_le_bytes());
    o.extend(n.to_le_bytes());
    o.extend((dir.len() as u32).to_le_bytes());
    o.extend(at.to_le_bytes());
    o.extend(0u16.to_le_bytes());
    o
}

const B64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

pub fn base64(d: &[u8]) -> String {
    let mut s = String::with_capacity(d.len() * 4 / 3 + 4);
    for c in d.chunks(3) {
        let v = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        for i in 0..4 {
            s.push(if i <= c.len() { B64[(v >> (18 - 6 * i)) as usize & 63] as char } else { '=' });
        }
    }
    s
}

pub fn from_base64(s: &str) -> Result<Vec<u8>, String> {
    let mut o = Vec::new();
    let (mut v, mut n) = (0u32, 0);
    for b in s.bytes().filter(|b| !b.is_ascii_whitespace() && *b != b'=') {
        let k = B64.iter().position(|c| *c == b).ok_or("Bad image data.")? as u32;
        v = v << 6 | k;
        n += 6;
        if n >= 8 {
            n -= 8;
            o.push((v >> n) as u8);
            v &= (1 << n) - 1;
        }
    }
    Ok(o)
}

pub fn f32_base64(v: impl IntoIterator<Item = f64>) -> String {
    base64(&v.into_iter().flat_map(|x| (x as f32).to_le_bytes()).collect::<Vec<_>>())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::spring::SpringSpec;

    #[test]
    fn known_checksums_and_encodings() {
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
        for (a, b) in [("", ""), ("f", "Zg=="), ("fo", "Zm8="), ("foo", "Zm9v"), ("foob", "Zm9vYg==")] {
            assert_eq!(base64(a.as_bytes()), b);
            assert_eq!(from_base64(b).unwrap(), a.as_bytes());
        }
        assert!(from_base64("!").is_err());
    }

    #[test]
    fn stl_has_the_right_size() {
        let m = crate::mesh::spring_mesh(&SpringSpec::default().build().unwrap(), 24, 4);
        assert_eq!(stl(&m).len(), 84 + 50 * m.t.len());
        assert_eq!(obj(&m, "a b").lines().filter(|l| l.starts_with("f ")).count(), m.t.len());
    }
}
