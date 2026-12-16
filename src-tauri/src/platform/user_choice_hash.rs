//! El `Hash` de `FileExts\.<ext>\UserChoice` (15-12, Romen: «si hago doble
//! clic me pregunta qué quiero usar»). Cuando una extensión tiene otras apps
//! en `OpenWithProgids` (VS Code, Cursor, Zed…) y nadie eligió en «Abrir con
//! › Siempre», Windows la resuelve como `Unknown` y saca «¿Cómo quieres abrir
//! este archivo?» aunque su tipo de archivo diga «Ejecutar en WTerminal». La
//! elección solo vale si lleva este hash: Windows lo calcula sobre la
//! extensión, el SID del usuario, el ProgID, el minuto en que se escribió la
//! clave y un texto fijo de `shell32.dll`, y descarta la elección si no
//! cuadra.
//!
//! Es puro (sin registro) para probarlo en cualquier sistema; las pruebas
//! usan valores que Windows 11 24H2 dio por buenos en la VM.

/// El texto fijo que Windows mezcla en el hash (está en `shell32.dll`).
const USER_EXPERIENCE: &str =
    "User Choice set via Windows User Experience {D18B6DD5-6124-4341-9318-804003BAFA0B}";

/// Cien nanosegundos por minuto: el hash usa la hora de la clave sin segundos.
const FILETIME_MINUTE: u64 = 600_000_000;

/// El `Hash` para `ext` (con el punto, `.sh`), el SID en texto, el ProgID y
/// la hora de escritura de la clave `UserChoice` (FILETIME en UTC).
pub fn user_choice_hash(ext: &str, sid: &str, prog_id: &str, written_filetime: u64) -> String {
    use base64::Engine as _;
    let minute = written_filetime - written_filetime % FILETIME_MINUTE;
    let input = format!("{ext}{sid}{prog_id}{minute:016x}{USER_EXPERIENCE}").to_lowercase();
    let mut data: Vec<u8> = input.encode_utf16().flat_map(u16::to_le_bytes).collect();
    data.extend_from_slice(&[0, 0]);
    base64::engine::general_purpose::STANDARD.encode(microsoft_hash(&data))
}

fn microsoft_hash(data: &[u8]) -> [u8; 8] {
    let digest = md5(data);
    let word = |bytes: &[u8], index: usize| {
        u32::from_le_bytes([
            bytes[index * 4],
            bytes[index * 4 + 1],
            bytes[index * 4 + 2],
            bytes[index * 4 + 3],
        ])
    };
    let dwords = data.len() / 4;
    let pairs = (dwords - dwords % 2) / 2;
    let m0 = word(&digest, 0) | 1;
    let m1 = word(&digest, 1) | 1;
    let hi = |value: u32| value >> 16;

    let md51 = m0.wrapping_add(0x69FB_0000);
    let md52 = m1.wrapping_add(0x13DB_0000);
    let (mut out1, mut out2, mut cache) = (0u32, 0u32, 0u32);
    for pair in 0..pairs {
        let r0 = word(data, 2 * pair).wrapping_add(out1);
        let r1 = word(data, 2 * pair + 1);
        let r2a = r0
            .wrapping_mul(md51)
            .wrapping_sub(0x10FA_9605u32.wrapping_mul(hi(r0)));
        let r2b = 0x79F8_A395u32
            .wrapping_mul(r2a)
            .wrapping_add(0x689B_6B9Fu32.wrapping_mul(hi(r2a)));
        let r3 = 0xEA97_0001u32
            .wrapping_mul(r2b)
            .wrapping_sub(0x3C10_1569u32.wrapping_mul(hi(r2b)));
        let r4 = r3.wrapping_add(r1);
        let r5 = cache.wrapping_add(r3);
        let r6a = r4
            .wrapping_mul(md52)
            .wrapping_sub(0x3CE8_EC25u32.wrapping_mul(hi(r4)));
        let r6b = 0x59C3_AF2Du32
            .wrapping_mul(r6a)
            .wrapping_sub(0x2232_E0F1u32.wrapping_mul(hi(r6a)));
        out1 = 0x1EC9_0001u32
            .wrapping_mul(r6b)
            .wrapping_add(0x35BD_1EC9u32.wrapping_mul(hi(r6b)));
        out2 = r5.wrapping_add(out1);
        cache = out2;
    }
    let (first1, first2) = (out1, out2);

    out1 = 0;
    cache = 0;
    for pair in 0..pairs {
        let r0 = word(data, 2 * pair).wrapping_add(out1);
        let r1a = r0.wrapping_mul(m0);
        let r1b = 0xB111_0000u32
            .wrapping_mul(r1a)
            .wrapping_sub(0x3067_4EEFu32.wrapping_mul(hi(r1a)));
        let r2a = 0x5B9F_0000u32
            .wrapping_mul(r1b)
            .wrapping_sub(0x78F7_A461u32.wrapping_mul(hi(r1b)));
        let r2b = 0x12CE_B96Du32
            .wrapping_mul(hi(r2a))
            .wrapping_sub(0x4693_0000u32.wrapping_mul(r2a));
        let r3 = 0x1D83_0000u32
            .wrapping_mul(r2b)
            .wrapping_add(0x257E_1D83u32.wrapping_mul(hi(r2b)));
        let r4a = m1.wrapping_mul(r3.wrapping_add(word(data, 2 * pair + 1)));
        let r4b = 0x16F5_0000u32
            .wrapping_mul(r4a)
            .wrapping_sub(0x5D8B_E90Bu32.wrapping_mul(hi(r4a)));
        let r5a = 0x96FF_0000u32
            .wrapping_mul(r4b)
            .wrapping_sub(0x2C7C_6901u32.wrapping_mul(hi(r4b)));
        let r5b = 0x2B89_0000u32
            .wrapping_mul(r5a)
            .wrapping_add(0x7C93_2B89u32.wrapping_mul(hi(r5a)));
        out1 = 0x9F69_0000u32
            .wrapping_mul(r5b)
            .wrapping_sub(0x405B_6097u32.wrapping_mul(hi(r5b)));
        out2 = out1.wrapping_add(cache).wrapping_add(r3);
        cache = out2;
    }

    let mut hash = [0u8; 8];
    hash[..4].copy_from_slice(&(first1 ^ out1).to_le_bytes());
    hash[4..].copy_from_slice(&(first2 ^ out2).to_le_bytes());
    hash
}

/// MD5 (RFC 1321): solo para este hash de Windows, no para seguridad.
fn md5(input: &[u8]) -> [u8; 16] {
    const SHIFTS: [u32; 64] = [
        7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 5, 9, 14, 20, 5, 9, 14, 20, 5,
        9, 14, 20, 5, 9, 14, 20, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 6, 10,
        15, 21, 6, 10, 15, 21, 6, 10, 15, 21, 6, 10, 15, 21,
    ];
    let table: Vec<u32> = (0..64)
        .map(|index| ((index as f64 + 1.0).sin().abs() * 4_294_967_296.0) as u32)
        .collect();
    let mut message = input.to_vec();
    let bit_length = (input.len() as u64).wrapping_mul(8);
    message.push(0x80);
    while message.len() % 64 != 56 {
        message.push(0);
    }
    message.extend_from_slice(&bit_length.to_le_bytes());

    let mut state = [0x6745_2301u32, 0xEFCD_AB89, 0x98BA_DCFE, 0x1032_5476];
    for chunk in message.chunks(64) {
        let words: Vec<u32> = chunk
            .chunks(4)
            .map(|bytes| u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
            .collect();
        let [mut a, mut b, mut c, mut d] = state;
        for round in 0..64 {
            let (f, g) = match round / 16 {
                0 => ((b & c) | (!b & d), round),
                1 => ((d & b) | (!d & c), (5 * round + 1) % 16),
                2 => (b ^ c ^ d, (3 * round + 5) % 16),
                _ => (c ^ (b | !d), (7 * round) % 16),
            };
            let rotated = a
                .wrapping_add(f)
                .wrapping_add(table[round])
                .wrapping_add(words[g])
                .rotate_left(SHIFTS[round]);
            a = d;
            d = c;
            c = b;
            b = b.wrapping_add(rotated);
        }
        state[0] = state[0].wrapping_add(a);
        state[1] = state[1].wrapping_add(b);
        state[2] = state[2].wrapping_add(c);
        state[3] = state[3].wrapping_add(d);
    }
    let mut digest = [0u8; 16];
    for (index, value) in state.iter().enumerate() {
        digest[index * 4..index * 4 + 4].copy_from_slice(&value.to_le_bytes());
    }
    digest
}

/// FILETIME (UTC, cientos de nanosegundos desde 1601) de una fecha y hora.
pub fn filetime_utc(
    year: i32,
    month: u32,
    day: u32,
    hour: u32,
    minute: u32,
    second: u32,
) -> Option<u64> {
    let epoch = chrono::NaiveDate::from_ymd_opt(1601, 1, 1)?.and_hms_opt(0, 0, 0)?;
    let moment =
        chrono::NaiveDate::from_ymd_opt(year, month, day)?.and_hms_opt(hour, minute, second)?;
    u64::try_from((moment - epoch).num_seconds())
        .ok()
        .map(|seconds| seconds * 10_000_000)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SID: &str = "S-1-5-21-1111111111-2222222222-3333333333-1001";

    #[test]
    fn md5_da_los_valores_del_rfc() {
        let hex = |bytes: [u8; 16]| {
            bytes
                .iter()
                .map(|byte| format!("{byte:02x}"))
                .collect::<String>()
        };
        assert_eq!(hex(md5(b"")), "d41d8cd98f00b204e9800998ecf8427e");
        assert_eq!(hex(md5(b"abc")), "900150983cd24fb0d6963f7d28e17f72");
        assert_eq!(
            hex(md5(
                b"12345678901234567890123456789012345678901234567890123456789012345678901234567890"
            )),
            "57edf4a22be3c955ac49da2e2107b67a"
        );
    }

    #[test]
    fn el_filetime_es_el_de_windows() {
        // [DateTime]::new(2026,12,15,0,1,0,'Utc').ToFileTimeUtc()
        assert_eq!(
            filetime_utc(2026, 12, 15, 0, 1, 0),
            Some(134_417_664_600_000_000)
        );
    }

    #[test]
    fn el_hash_coincide_con_el_que_windows_acepta() {
        // Valores del mismo algoritmo que dio el hash guardado por Windows en
        // seis elecciones reales de la VM (.3g2, .3gp, .aac…), con un SID
        // inventado y las 00:01 UTC del 15-12-2026.
        let at = 134_417_664_600_000_000;
        assert_eq!(
            user_choice_hash(".sh", SID, "sh_auto_file", at),
            "S35rCvj/8L0="
        );
        assert_eq!(
            user_choice_hash(".ps1", SID, "Microsoft.PowerShellScript.1", at),
            "d4H2ubS8CaM="
        );
        assert_eq!(
            user_choice_hash(".py", SID, "Python.File", at),
            "evf+yvat6ZU="
        );
        assert_eq!(
            user_choice_hash(".mysh", SID, "WTerminal.Script.mysh", at),
            "x42/SbDVoEk="
        );
    }

    #[test]
    fn los_segundos_no_cuentan_y_el_minuto_si() {
        let at = 134_417_664_600_000_000;
        assert_eq!(
            user_choice_hash(".sh", SID, "sh_auto_file", at + 59 * 10_000_000),
            user_choice_hash(".sh", SID, "sh_auto_file", at)
        );
        assert_ne!(
            user_choice_hash(".sh", SID, "sh_auto_file", at + FILETIME_MINUTE),
            user_choice_hash(".sh", SID, "sh_auto_file", at)
        );
    }
}
