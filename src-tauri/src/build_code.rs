//! Código de build do Deadlock ("Colar build" no editor de builds): `base64(zstd(CMsgHeroBuild))`,
//! que começa com `KLUv` (o número mágico do zstd, `28 B5 2F FD`, em base64).
//!
//! - A mensagem é a `CMsgHeroBuild` de `citadel_gcmessages_common.proto` (SteamDatabase/GameTracking-Deadlock),
//!   escrita aqui à mão com o `prost` (sem protoc). Repetidos escalares vão sem `packed`, como no proto2.
//! - O zstd é um quadro com um bloco cru (sem compressão), escrito aqui mesmo: é zstd válido e o jogo aceita,
//!   segundo os projetos da comunidade que testaram no jogo (JoniSmiff/Deadlock-Browser-Build-Maker,
//!   nowonderwhyy/deadlock-builds). O cliente recusa conteúdo maior que 3× o quadro, e um bloco cru tem 1×.
//! - Regras do cliente (mesmas fontes): `hero_build_id != 0`, código com no máximo 131 072 caracteres e,
//!   desde a atualização de 6/10/2026, mensagem de no máximo 16 000 bytes para publicar.
//! - Ids de item, habilidade e tag são o MurmurHash2 do nome interno com a semente `0x31415926` ([`murmur2`]).
//!
//! Nada aqui fala com o jogo: o código vai para o clipboard só quando o jogador clica (CLAUDE.md).

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use prost::Message;

/// Maior mensagem que o jogo publica (bytes do protobuf).
pub const MAX_MESSAGE: usize = 16_000;
/// Maior código que o "Colar build" lê.
pub const MAX_CODE: usize = 0x20000;
/// Id de build usado nos códigos gerados (precisa ser diferente de zero; o jogo troca ao salvar).
pub const PASTE_BUILD_ID: u32 = 1;

/// `ECurrencyType` do jogo: destravar a habilidade e pontos de habilidade.
pub const CURRENCY_UNLOCK: i32 = 2;
pub const CURRENCY_POINTS: i32 = 1;

#[derive(Clone, PartialEq, Message)]
pub struct HeroBuild {
    #[prost(uint32, optional, tag = "1")]
    pub hero_build_id: Option<u32>,
    #[prost(uint32, optional, tag = "2")]
    pub hero_id: Option<u32>,
    #[prost(uint32, optional, tag = "3")]
    pub author_account_id: Option<u32>,
    #[prost(uint32, optional, tag = "4")]
    pub last_updated_timestamp: Option<u32>,
    #[prost(string, optional, tag = "5")]
    pub name: Option<String>,
    #[prost(string, optional, tag = "6")]
    pub description: Option<String>,
    #[prost(uint32, optional, tag = "7")]
    pub language: Option<u32>,
    #[prost(uint32, optional, tag = "8")]
    pub version: Option<u32>,
    #[prost(uint32, optional, tag = "9")]
    pub origin_build_id: Option<u32>,
    #[prost(message, optional, tag = "10")]
    pub details: Option<Details>,
    #[prost(uint32, repeated, packed = "false", tag = "11")]
    pub tags: Vec<u32>,
    #[prost(bool, optional, tag = "12")]
    pub development_build: Option<bool>,
    #[prost(uint32, optional, tag = "13")]
    pub publish_timestamp: Option<u32>,
}

/// `CMsgHeroBuild.Details_V0`.
#[derive(Clone, PartialEq, Message)]
pub struct Details {
    #[prost(message, repeated, tag = "1")]
    pub mod_categories: Vec<ModCategory>,
    #[prost(message, optional, tag = "2")]
    pub ability_order: Option<AbilityOrder>,
}

/// `CMsgHeroBuild.BuildModCategory`: um bloco de itens da loja.
#[derive(Clone, PartialEq, Message)]
pub struct ModCategory {
    #[prost(message, repeated, tag = "1")]
    pub mods: Vec<ModEntry>,
    #[prost(string, optional, tag = "2")]
    pub name: Option<String>,
    #[prost(string, optional, tag = "3")]
    pub description: Option<String>,
    #[prost(float, optional, tag = "4")]
    pub width: Option<f32>,
    #[prost(float, optional, tag = "5")]
    pub height: Option<f32>,
    #[prost(bool, optional, tag = "6")]
    pub optional: Option<bool>,
}

/// `CMsgHeroBuild.BuildModEntry`: um item, com anotação opcional.
#[derive(Clone, PartialEq, Message)]
pub struct ModEntry {
    #[prost(uint32, optional, tag = "1")]
    pub ability_id: Option<u32>,
    #[prost(string, optional, tag = "2")]
    pub annotation: Option<String>,
    #[prost(uint32, optional, tag = "3")]
    pub required_flex_slots: Option<u32>,
    #[prost(uint32, optional, tag = "4")]
    pub sell_priority: Option<u32>,
    #[prost(uint32, optional, tag = "5")]
    pub imbue_target_ability_id: Option<u32>,
}

/// `CMsgHeroBuild.AbilityOrder`.
#[derive(Clone, PartialEq, Message)]
pub struct AbilityOrder {
    #[prost(message, repeated, tag = "1")]
    pub currency_changes: Vec<CurrencyChange>,
}

/// `CMsgHeroBuild.CurrencyChange`: um ponto gasto numa habilidade.
#[derive(Clone, PartialEq, Message)]
pub struct CurrencyChange {
    #[prost(uint32, optional, tag = "1")]
    pub ability_id: Option<u32>,
    #[prost(int32, optional, tag = "2")]
    pub currency_type: Option<i32>,
    #[prost(int32, optional, tag = "3")]
    pub delta: Option<i32>,
    #[prost(string, optional, tag = "4")]
    pub annotation: Option<String>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Error {
    /// A mensagem passou de [`MAX_MESSAGE`] bytes.
    TooBig(usize),
    /// Não é um código `KLUv…` que este módulo saiba ler.
    Invalid(&'static str),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::TooBig(n) => write!(f, "build grande demais ({n} de {MAX_MESSAGE} bytes)"),
            Error::Invalid(why) => write!(f, "código de build inválido: {why}"),
        }
    }
}

/// Item de uma categoria (para montar a build).
pub struct Item<'a> {
    pub id: u32,
    pub annotation: Option<&'a str>,
}

impl ModCategory {
    /// Categoria com os itens na ordem, do tamanho que o editor usaria (medido pelo JoniSmiff:
    /// 12 + 81,75 por item numa linha, até 13 por linha; cada linha a mais soma ~112 de altura).
    pub fn new(name: &str, items: &[Item], optional: bool) -> ModCategory {
        const PER_ROW: usize = 13;
        let n = items.len().clamp(1, PER_ROW);
        let rows = items.len().div_ceil(PER_ROW).max(1);
        ModCategory {
            mods: items
                .iter()
                .map(|i| ModEntry {
                    ability_id: Some(i.id),
                    annotation: i.annotation.map(String::from),
                    // O jogo grava 0 aqui sempre que o item tem anotação.
                    sell_priority: i.annotation.map(|_| 0),
                    ..Default::default()
                })
                .collect(),
            name: Some(name.to_string()),
            description: Some(String::new()),
            width: Some(12.0 + 81.75 * n as f32),
            height: (rows > 1).then(|| 178.5 + 112.125 * (rows - 1) as f32),
            optional: optional.then_some(true),
        }
    }
}

/// Ordem de habilidades no formato da build: a primeira vez de cada habilidade é o destravar (`-1` de
/// destravar), as seguintes custam 1, 2 e 5 pontos.
pub fn ability_order(abilities: &[u32]) -> AbilityOrder {
    let mut seen: Vec<(u32, usize)> = Vec::new();
    let currency_changes = abilities
        .iter()
        .filter_map(|&id| {
            let n = match seen.iter_mut().find(|(a, _)| *a == id) {
                Some((_, n)) => {
                    *n += 1;
                    *n
                }
                None => {
                    seen.push((id, 0));
                    0
                }
            };
            let (currency, delta) = match n {
                0 => (CURRENCY_UNLOCK, -1),
                1 => (CURRENCY_POINTS, -1),
                2 => (CURRENCY_POINTS, -2),
                3 => (CURRENCY_POINTS, -5),
                _ => return None,
            };
            Some(CurrencyChange {
                ability_id: Some(id),
                currency_type: Some(currency),
                delta: Some(delta),
                annotation: None,
            })
        })
        .collect();
    AbilityOrder { currency_changes }
}

impl HeroBuild {
    /// Build nova para colar: id fixo diferente de zero, idioma e versão 0 (como nas cópias do jogo).
    pub fn new(
        hero_id: u32,
        name: &str,
        description: &str,
        categories: Vec<ModCategory>,
        abilities: Option<AbilityOrder>,
    ) -> HeroBuild {
        HeroBuild {
            hero_build_id: Some(PASTE_BUILD_ID),
            hero_id: Some(hero_id),
            name: Some(name.to_string()),
            description: Some(description.to_string()),
            language: Some(0),
            version: Some(0),
            details: Some(Details {
                mod_categories: categories,
                ability_order: abilities.filter(|a| !a.currency_changes.is_empty()),
            }),
            ..Default::default()
        }
    }
}

/// Código `KLUv…` da build. Recusa mensagem maior que o jogo aceita.
pub fn encode(build: &HeroBuild) -> Result<String, Error> {
    let mut build = build.clone();
    if build.hero_build_id.unwrap_or(0) == 0 {
        build.hero_build_id = Some(PASTE_BUILD_ID);
    }
    let raw = build.encode_to_vec();
    if raw.len() > MAX_MESSAGE {
        return Err(Error::TooBig(raw.len()));
    }
    let code = STANDARD.encode(zstd_raw_frame(&raw));
    debug_assert!(code.starts_with("KLUv") && code.len() <= MAX_CODE);
    Ok(code)
}

/// Lê um código gerado por [`encode`] (quadro zstd com blocos crus ou RLE). Os códigos copiados do
/// próprio jogo vêm comprimidos de verdade: esses não são lidos aqui (o app não precisa).
pub fn decode(code: &str) -> Result<HeroBuild, Error> {
    let code = code.trim();
    if code.len() > MAX_CODE || !code.starts_with("KLUv") {
        return Err(Error::Invalid("não começa com KLUv"));
    }
    let bytes = STANDARD
        .decode(code)
        .map_err(|_| Error::Invalid("base64"))?;
    let raw = zstd_read_uncompressed(&bytes)?;
    HeroBuild::decode(raw.as_slice()).map_err(|_| Error::Invalid("protobuf"))
}

const ZSTD_MAGIC: [u8; 4] = [0x28, 0xB5, 0x2F, 0xFD];
/// Maior bloco do zstd.
const ZSTD_BLOCK_MAX: usize = 128 * 1024;

/// Quadro zstd de segmento único com o conteúdo num bloco cru (RFC 8878, 3.1.1).
fn zstd_raw_frame(data: &[u8]) -> Vec<u8> {
    let n = data.len();
    let mut out = Vec::with_capacity(n + 16);
    out.extend_from_slice(&ZSTD_MAGIC);
    // Descritor: Single_Segment = 1 (bit 5) e o tamanho do campo Frame_Content_Size (bits 7–6).
    match n {
        0..=255 => out.extend_from_slice(&[0x20, n as u8]),
        256..=65_791 => {
            out.push(0x60);
            out.extend_from_slice(&((n - 256) as u16).to_le_bytes());
        }
        _ => {
            out.push(0xA0);
            out.extend_from_slice(&(n as u32).to_le_bytes());
        }
    }
    let mut chunks = data.chunks(ZSTD_BLOCK_MAX).peekable();
    if chunks.peek().is_none() {
        out.extend_from_slice(&[1, 0, 0]); // um bloco cru vazio, o último
    }
    while let Some(chunk) = chunks.next() {
        let last = u32::from(chunks.peek().is_none());
        let header = last | ((chunk.len() as u32) << 3); // Block_Type 0 = Raw
        out.extend_from_slice(&header.to_le_bytes()[..3]);
        out.extend_from_slice(chunk);
    }
    out
}

/// Conteúdo de um quadro zstd sem blocos comprimidos (crus ou RLE).
fn zstd_read_uncompressed(frame: &[u8]) -> Result<Vec<u8>, Error> {
    let bad = Error::Invalid;
    if frame.len() < 6 || frame[..4] != ZSTD_MAGIC {
        return Err(bad("zstd"));
    }
    let fhd = frame[4];
    let single = fhd & 0x20 != 0;
    let dict_len = [0, 1, 2, 4][usize::from(fhd & 3)];
    let fcs_len = match fhd >> 6 {
        0 => usize::from(single),
        1 => 2,
        2 => 4,
        _ => 8,
    };
    let has_checksum = fhd & 0x04 != 0;
    let mut pos = 5 + usize::from(!single) + dict_len + fcs_len;
    let mut out = Vec::new();
    loop {
        let h = frame.get(pos..pos + 3).ok_or(bad("bloco truncado"))?;
        let header = u32::from(h[0]) | u32::from(h[1]) << 8 | u32::from(h[2]) << 16;
        pos += 3;
        let size = (header >> 3) as usize;
        match (header >> 1) & 3 {
            0 => {
                out.extend_from_slice(frame.get(pos..pos + size).ok_or(bad("bloco truncado"))?);
                pos += size;
            }
            1 => {
                let b = *frame.get(pos).ok_or(bad("bloco truncado"))?;
                out.resize(out.len() + size, b);
                pos += 1;
            }
            _ => return Err(bad("bloco comprimido")),
        }
        if out.len() > 4 * MAX_CODE {
            return Err(bad("grande demais"));
        }
        if header & 1 == 1 {
            break;
        }
    }
    if has_checksum && frame.len() < pos + 4 {
        return Err(bad("checksum truncado"));
    }
    Ok(out)
}

/// MurmurHash2 de 32 bits com a semente do Source 2 (`0x31415926`): o id de item, habilidade ou tag a
/// partir do nome interno (`upgrade_clip_size` → 1548066885).
pub fn murmur2(name: &str) -> u32 {
    const M: u32 = 0x5BD1_E995;
    let key = name.as_bytes();
    let mut h = 0x3141_5926_u32 ^ key.len() as u32;
    let (chunks, rest) = key.as_chunks::<4>();
    for c in chunks {
        let mut k = u32::from_le_bytes(*c).wrapping_mul(M);
        k ^= k >> 24;
        h = h.wrapping_mul(M) ^ k.wrapping_mul(M);
    }
    if rest.len() == 3 {
        h ^= u32::from(rest[2]) << 16;
    }
    if rest.len() >= 2 {
        h ^= u32::from(rest[1]) << 8;
    }
    if !rest.is_empty() {
        h ^= u32::from(rest[0]);
        h = h.wrapping_mul(M);
    }
    h ^= h >> 13;
    h = h.wrapping_mul(M);
    h ^ (h >> 15)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Read;

    fn sample() -> HeroBuild {
        // Infernus: Extended Magazine (arma), Extra Regen (vitalidade), Extra Spirit (espírito).
        let early = [
            Item {
                id: 1548066885,
                annotation: Some("WR 54,1% · escolha 61%"),
            },
            Item {
                id: 2829638276,
                annotation: None,
            },
            Item {
                id: 968099481,
                annotation: Some("WPA +1,2"),
            },
        ];
        let order = [
            1593133799, 1593133799, 3516947824, 3516947824, 491391007, 1593133799, 1142270357,
            1593133799, 491391007, 3516947824, 491391007, 491391007, 3516947824, 1142270357,
            1142270357, 1142270357,
        ];
        HeroBuild::new(
            1,
            "Infernus · Início · WR 54%",
            "Deadlock Companion",
            vec![
                ModCategory::new("Início · WR 54,0%", &early, false),
                ModCategory::new("Situacional", &early[..1], true),
            ],
            Some(ability_order(&order)),
        )
    }

    /// Ruzstd é um decodificador independente: o quadro cru tem que ser zstd válido.
    fn ruzstd_decode(frame: &[u8]) -> Vec<u8> {
        let mut src = frame;
        let mut dec = ruzstd::decoding::StreamingDecoder::new(&mut src).expect("quadro zstd");
        let mut out = Vec::new();
        dec.read_to_end(&mut out).expect("descomprimir");
        out
    }

    #[test]
    fn murmur2_matches_the_asset_ids() {
        // Ids conferidos em `/v1/assets/items` (2026-12-03).
        assert_eq!(murmur2(""), 3050872623);
        assert_eq!(murmur2("upgrade_clip_size"), 1548066885);
        assert_eq!(murmur2("ability_incendiary_projectile"), 491391007);
    }

    #[test]
    fn round_trip() {
        let build = sample();
        let code = encode(&build).unwrap();
        assert!(code.starts_with("KLUv"), "{code}");
        assert_eq!(decode(&code).unwrap(), build);
    }

    #[test]
    fn frame_is_real_zstd() {
        let build = sample();
        let code = encode(&build).unwrap();
        let frame = STANDARD.decode(&code).unwrap();
        let raw = ruzstd_decode(&frame);
        assert_eq!(raw, build.encode_to_vec());
        // Tamanhos que mudam o descritor do quadro (1, 2 e 4 bytes de tamanho; mais de um bloco).
        for n in [0, 1, 255, 256, 65_791, 65_792, 200_000] {
            let data: Vec<u8> = (0..n).map(|i| (i * 7 % 251) as u8).collect();
            let frame = zstd_raw_frame(&data);
            assert_eq!(ruzstd_decode(&frame), data, "n = {n}");
            assert_eq!(zstd_read_uncompressed(&frame).unwrap(), data, "n = {n}");
        }
    }

    #[test]
    fn decodes_a_compressed_frame_with_a_real_decoder() {
        // Como o jogo faz ao copiar: quadro comprimido de verdade. O app não lê esses, mas a mensagem
        // tem que sair igual de um zstd comum.
        let raw = sample().encode_to_vec();
        let frame = ruzstd::encoding::compress_to_vec(
            raw.as_slice(),
            ruzstd::encoding::CompressionLevel::Fastest,
        );
        let code = STANDARD.encode(&frame);
        assert!(code.starts_with("KLUv"));
        let back = HeroBuild::decode(ruzstd_decode(&frame).as_slice()).unwrap();
        assert_eq!(back, sample());
        // `decode` lê o que ele mesmo escreve; um bloco comprimido é recusado com clareza.
        match decode(&code) {
            Ok(b) => assert_eq!(b, sample()),
            Err(e) => assert_eq!(e, Error::Invalid("bloco comprimido")),
        }
    }

    #[test]
    fn wire_format_matches_the_proto() {
        // Uma build mínima, byte a byte: campos 1, 2, 5, 6, 7, 8 e 10 (categoria com um item anotado).
        let b = HeroBuild::new(
            7,
            "A",
            "",
            vec![ModCategory::new(
                "C",
                &[Item {
                    id: 300,
                    annotation: Some("x"),
                }],
                false,
            )],
            None,
        );
        let mut want = vec![
            0x08, 0x01, 0x10, 0x07, 0x2A, 0x01, b'A', 0x32, 0x00, 0x38, 0x00, 0x40, 0x00,
        ];
        // Categoria: item {1: 300, 2: "x", 4: 0}, nome "C", descrição "", largura 93.75.
        let item = [0x08, 0xAC, 0x02, 0x12, 0x01, b'x', 0x20, 0x00];
        let mut cat = vec![0x0A, item.len() as u8];
        cat.extend_from_slice(&item);
        cat.extend_from_slice(&[0x12, 0x01, b'C', 0x1A, 0x00, 0x25]);
        cat.extend_from_slice(&93.75f32.to_le_bytes());
        let mut details = vec![0x0A, cat.len() as u8];
        details.extend_from_slice(&cat);
        want.extend_from_slice(&[0x52, details.len() as u8]);
        want.extend_from_slice(&details);
        assert_eq!(b.encode_to_vec(), want);
    }

    #[test]
    fn ability_order_unlocks_then_upgrades() {
        let o = ability_order(&[5, 5, 6, 5, 5, 5]);
        let got: Vec<_> = o
            .currency_changes
            .iter()
            .map(|c| {
                (
                    c.ability_id.unwrap(),
                    c.currency_type.unwrap(),
                    c.delta.unwrap(),
                )
            })
            .collect();
        // O quinto ponto na mesma habilidade não existe (3 melhorias no máximo): fica de fora.
        assert_eq!(
            got,
            vec![(5, 2, -1), (5, 1, -1), (6, 2, -1), (5, 1, -2), (5, 1, -5)]
        );
    }

    #[test]
    fn refuses_builds_the_game_would_not_take() {
        let long = "x".repeat(MAX_MESSAGE);
        let b = HeroBuild::new(1, "n", &long, vec![], None);
        assert!(matches!(encode(&b), Err(Error::TooBig(_))));
        assert!(decode("AAAA").is_err());
        let mut zero = sample();
        zero.hero_build_id = Some(0);
        let back = decode(&encode(&zero).unwrap()).unwrap();
        assert_eq!(back.hero_build_id, Some(PASTE_BUILD_ID));
    }
}
