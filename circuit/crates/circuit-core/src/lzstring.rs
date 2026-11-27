//! LZ-String port (v1.4.4 algorithm, Pieroxy, MIT) — used by CircuitJS for
//! URL circuit export (`compressToEncodedURIComponent`). Faithful to the JS
//! reference: variable-width LZ78 codes with 8/16-bit literal markers.

const KEY_STR_URI_SAFE: &[u8; 65] =
    b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+-$";

struct BitWriter {
    bits_per_char: u32,
    val: u32,
    position: u32,
    out: Vec<u16>,
}

impl BitWriter {
    fn new(bits_per_char: u32) -> Self {
        BitWriter {
            bits_per_char,
            val: 0,
            position: 0,
            out: Vec::new(),
        }
    }

    // JS writes bits LSB-first of `value`, packing MSB-first into each char
    fn push_bit(&mut self, bit: u32) {
        self.val = (self.val << 1) | bit;
        if self.position == self.bits_per_char - 1 {
            self.position = 0;
            self.out.push(self.val as u16);
            self.val = 0;
        } else {
            self.position += 1;
        }
    }

    fn write_bits(&mut self, mut value: u32, nbits: u32) {
        for _ in 0..nbits {
            self.push_bit(value & 1);
            value >>= 1;
        }
    }

    fn finish(mut self) -> Vec<u16> {
        loop {
            self.val <<= 1;
            if self.position == self.bits_per_char - 1 {
                self.out.push(self.val as u16);
                break;
            }
            self.position += 1;
        }
        self.out
    }
}

fn compress_units(units: &[u16], bits_per_char: u32) -> Vec<u16> {
    use std::collections::HashMap;
    let mut dict: HashMap<Vec<u16>, u32> = HashMap::new();
    let mut create: HashMap<Vec<u16>, bool> = HashMap::new();
    let mut enlarge_in: u32 = 2;
    let mut dict_size: u32 = 3;
    let mut num_bits: u32 = 2;
    let mut w: Vec<u16> = Vec::new();
    let mut bw = BitWriter::new(bits_per_char);

    fn emit_w(
        bw: &mut BitWriter,
        w: &[u16],
        dict: &HashMap<Vec<u16>, u32>,
        create: &mut HashMap<Vec<u16>, bool>,
        enlarge_in: &mut u32,
        num_bits: &mut u32,
    ) {
        if create.contains_key(w) {
            let c = w[0] as u32;
            if c < 256 {
                bw.write_bits(0, *num_bits);
                bw.write_bits(c, 8);
            } else {
                bw.write_bits(1, *num_bits);
                bw.write_bits(c, 16);
            }
            *enlarge_in -= 1;
            if *enlarge_in == 0 {
                *enlarge_in = 1 << *num_bits;
                *num_bits += 1;
            }
            create.remove(w);
        } else {
            bw.write_bits(dict[w], *num_bits);
        }
        *enlarge_in -= 1;
        if *enlarge_in == 0 {
            *enlarge_in = 1 << *num_bits;
            *num_bits += 1;
        }
    }

    for &c in units {
        let cs = vec![c];
        if !dict.contains_key(&cs) {
            dict.insert(cs.clone(), dict_size);
            dict_size += 1;
            create.insert(cs, true);
        }
        let mut wc = w.clone();
        wc.push(c);
        if dict.contains_key(&wc) {
            w = wc;
        } else {
            emit_w(&mut bw, &w, &dict, &mut create, &mut enlarge_in, &mut num_bits);
            dict.insert(wc, dict_size);
            dict_size += 1;
            w = vec![c];
        }
    }

    if !w.is_empty() {
        emit_w(&mut bw, &w, &dict, &mut create, &mut enlarge_in, &mut num_bits);
    }

    // end marker: code 2
    bw.write_bits(2, num_bits);
    bw.finish()
}

struct BitReader<'a> {
    get: &'a dyn Fn(usize) -> u32,
    val: u32,
    position: u32,
    reset_value: u32,
    index: usize,
}

impl<'a> BitReader<'a> {
    fn new(get: &'a dyn Fn(usize) -> u32, reset_value: u32) -> Self {
        BitReader {
            get,
            val: get(0),
            position: reset_value,
            reset_value,
            index: 1,
        }
    }

    fn read_bits(&mut self, nbits: u32) -> u32 {
        let mut bits = 0u32;
        let mut power = 1u32;
        let maxpower = 1u32 << nbits;
        while power != maxpower {
            let resb = self.val & self.position;
            self.position >>= 1;
            if self.position == 0 {
                self.position = self.reset_value;
                self.val = (self.get)(self.index);
                self.index += 1;
            }
            bits |= if resb > 0 { power } else { 0 };
            power <<= 1;
        }
        bits
    }
}

fn decompress_units(get: &dyn Fn(usize) -> u32, reset_value: u32, length: usize) -> Option<Vec<u16>> {
    let mut br = BitReader::new(get, reset_value);
    let mut dictionary: Vec<Vec<u16>> = vec![Vec::new(), Vec::new(), Vec::new()];
    let mut enlarge_in: u32 = 4;
    let mut num_bits: u32 = 3;

    let c: Vec<u16> = match br.read_bits(2) {
        0 => vec![br.read_bits(8) as u16],
        1 => vec![br.read_bits(16) as u16],
        2 => return Some(Vec::new()),
        _ => return None,
    };
    dictionary.push(c.clone());
    let mut w = c.clone();
    let mut result: Vec<u16> = c;

    loop {
        // JS: if (data.index > length) return ''
        if br.index > length {
            return Some(Vec::new());
        }
        let code = br.read_bits(num_bits);
        let cidx: usize;
        match code {
            0 => {
                let lit = br.read_bits(8) as u16;
                dictionary.push(vec![lit]);
                cidx = dictionary.len() - 1;
                enlarge_in -= 1;
            }
            1 => {
                let lit = br.read_bits(16) as u16;
                dictionary.push(vec![lit]);
                cidx = dictionary.len() - 1;
                enlarge_in -= 1;
            }
            2 => return Some(result),
            other => {
                cidx = other as usize;
            }
        }
        if enlarge_in == 0 {
            enlarge_in = 1 << num_bits;
            num_bits += 1;
        }
        let entry: Vec<u16> = if cidx < dictionary.len() {
            dictionary[cidx].clone()
        } else if cidx == dictionary.len() {
            let mut e = w.clone();
            e.push(w[0]);
            e
        } else {
            return None;
        };
        result.extend_from_slice(&entry);
        let mut add = w.clone();
        add.push(entry[0]);
        dictionary.push(add);
        enlarge_in -= 1;
        w = entry;
        if enlarge_in == 0 {
            enlarge_in = 1 << num_bits;
            num_bits += 1;
        }
    }
}

fn to_utf16(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

fn from_utf16(units: &[u16]) -> Option<String> {
    String::from_utf16(units).ok()
}

/// LZString.compress (raw 16-bit chars). Returns UTF-16 code units: the JS
/// original emits each char via String.fromCharCode, which may produce lone
/// surrogates that a Rust String cannot hold.
pub fn compress(input: &str) -> Vec<u16> {
    compress_units(&to_utf16(input), 16)
}

/// LZString.decompress
pub fn decompress(compressed: &[u16]) -> Option<String> {
    if compressed.is_empty() {
        return None;
    }
    let len = compressed.len();
    let get = move |i: usize| -> u32 { *compressed.get(i).unwrap_or(&0) as u32 };
    let out = decompress_units(&get, 32768, len)?;
    from_utf16(&out)
}

/// LZString.compressToEncodedURIComponent
pub fn compress_to_encoded_uri_component(input: &str) -> String {
    let codes = compress_units(&to_utf16(input), 6);
    codes
        .iter()
        .map(|&c| KEY_STR_URI_SAFE[c as usize] as char)
        .collect()
}

/// LZString.decompressFromEncodedURIComponent
pub fn decompress_from_encoded_uri_component(compressed: &str) -> Option<String> {
    if compressed.is_empty() {
        return None;
    }
    let fixed = compressed.replace(' ', "+");
    let table = build_uri_table();
    let vals: Vec<u32> = fixed
        .bytes()
        .map(|b| table[b as usize].max(0) as u32)
        .collect();
    let len = vals.len();
    let get = move |i: usize| -> u32 { *vals.get(i).unwrap_or(&0) };
    let out = decompress_units(&get, 32, len)?;
    from_utf16(&out)
}

fn build_uri_table() -> [i8; 256] {
    let mut t = [-1i8; 256];
    for (i, &c) in KEY_STR_URI_SAFE.iter().enumerate() {
        t[c as usize] = i as i8;
    }
    t
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_basic() {
        for s in [
            "",
            "a",
            "Hello world!",
            "aaaaaaaaaaaaaaaaaaaa",
            "abcabcabcabcabcabcabcabc",
            "The quick brown fox jumps over the lazy dog",
        ] {
            let c = compress(s);
            assert_eq!(decompress(&c).as_deref(), Some(s), "raw: {s}");
            let u = compress_to_encoded_uri_component(s);
            assert_eq!(
                decompress_from_encoded_uri_component(&u).as_deref(),
                Some(s),
                "uri: {s}"
            );
        }
        // JS: decompress("") and decompressFromEncodedURIComponent("") are null
        assert_eq!(decompress(&[]), None);
        assert_eq!(decompress_from_encoded_uri_component(""), None);
    }

    #[test]
    fn round_trip_circuit_text() {
        let s = "$ 1 0.000005 10.20027730826997 50 5 50\nr 240 112 240 176 0 1000\nw 240 112 320 112 0\n\u{3a9} 50% \r\n end";
        let u = compress_to_encoded_uri_component(s);
        assert_eq!(decompress_from_encoded_uri_component(&u).as_deref(), Some(s));
        let c = compress(s);
        assert_eq!(decompress(&c).as_deref(), Some(s));
    }

    #[test]
    fn round_trip_unicode() {
        let s = "Ωµπ汉字 emoji 😀 test";
        let u = compress_to_encoded_uri_component(s);
        assert_eq!(decompress_from_encoded_uri_component(&u).as_deref(), Some(s));
    }

    #[test]
    fn uri_charset() {
        let u = compress_to_encoded_uri_component("some circuit $ text 123 !@#%^&*()");
        assert!(u
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'+' || b == b'-' || b == b'$'));
    }

    #[test]
    fn long_repetitive() {
        let s = "abc123 ".repeat(200);
        let u = compress_to_encoded_uri_component(&s);
        assert!(u.len() < s.len());
        assert_eq!(
            decompress_from_encoded_uri_component(&u).as_deref(),
            Some(s.as_str())
        );
    }
}
