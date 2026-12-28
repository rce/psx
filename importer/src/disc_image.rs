use std::fs::File;
use std::io::BufReader;
use std::path::Path;

use chd::Chd;

use crate::Result;

const SECTOR_SIZE: usize = 2048;
const VOLUME_DESCRIPTOR_SECTOR: u32 = 16;
const ROOT_DIRECTORY_RECORD: usize = 156;
const RAW_SECTOR_SYNC: [u8; 12] = [0, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 0];

pub fn read_serial(path: &Path) -> Result<Option<String>> {
    let mut disc = Disc::open(path)?;
    Ok(find_boot_config(|sector| disc.read_sector(sector))?
        .as_deref()
        .and_then(boot_serial))
}

struct Disc {
    chd: Chd<BufReader<File>>,
    compressed: Vec<u8>,
    hunk: Vec<u8>,
}

impl Disc {
    fn open(path: &Path) -> Result<Self> {
        let chd = Chd::open(BufReader::new(File::open(path)?), None)?;
        let hunk = chd.get_hunksized_buffer();
        Ok(Self {
            chd,
            compressed: Vec::new(),
            hunk,
        })
    }

    fn read_sector(&mut self, sector: u32) -> Result<Vec<u8>> {
        let stored_size = self.chd.header().unit_bytes() as usize;
        let sectors_per_hunk = (self.hunk.len() / stored_size.max(1)) as u32;
        if sectors_per_hunk == 0 {
            return Err("not a disc image".into());
        }
        self.chd
            .hunk(sector / sectors_per_hunk)?
            .read_hunk_in(&mut self.compressed, &mut self.hunk)?;
        let start = (sector % sectors_per_hunk) as usize * stored_size;
        sector_data(&self.hunk[start..start + stored_size])
            .map(<[u8]>::to_vec)
            .ok_or("sector is too short".into())
    }
}

fn sector_data(stored: &[u8]) -> Option<&[u8]> {
    let start = match stored.strip_prefix(&RAW_SECTOR_SYNC) {
        Some([_, _, _, 2, ..]) => 24,
        Some(_) => 16,
        None => 0,
    };
    stored.get(start..start + SECTOR_SIZE)
}

fn find_boot_config(
    mut read_sector: impl FnMut(u32) -> Result<Vec<u8>>,
) -> Result<Option<Vec<u8>>> {
    let descriptor = read_sector(VOLUME_DESCRIPTOR_SECTOR)?;
    if descriptor.get(1..6) != Some(b"CD001") {
        return Ok(None);
    }
    let Some(root) = DirectoryRecord::parse(&descriptor[ROOT_DIRECTORY_RECORD..]) else {
        return Ok(None);
    };
    for sector in 0..root.size.div_ceil(SECTOR_SIZE as u32) {
        let directory = read_sector(root.sector.saturating_add(sector))?;
        let mut remaining = directory.as_slice();
        while let Some(record) = DirectoryRecord::parse(remaining) {
            if record.name.eq_ignore_ascii_case(b"SYSTEM.CNF;1") {
                let mut config = read_sector(record.sector)?;
                config.truncate(record.size as usize);
                return Ok(Some(config));
            }
            remaining = &remaining[record.length..];
        }
    }
    Ok(None)
}

struct DirectoryRecord<'a> {
    length: usize,
    sector: u32,
    size: u32,
    name: &'a [u8],
}

impl<'a> DirectoryRecord<'a> {
    fn parse(bytes: &'a [u8]) -> Option<Self> {
        let length = usize::from(*bytes.first()?);
        let record = bytes.get(..length)?;
        let number = |start: usize| {
            let bytes = record.get(start..start + 4)?;
            Some(u32::from_le_bytes(bytes.try_into().ok()?))
        };
        let name_length = usize::from(*record.get(32)?);
        Some(Self {
            length,
            sector: number(2)?,
            size: number(10)?,
            name: record.get(33..33 + name_length)?,
        })
    }
}

fn boot_serial(config: &[u8]) -> Option<String> {
    let config = String::from_utf8_lossy(config);
    let program = config.lines().find_map(|line| {
        let (key, value) = line.split_once('=')?;
        key.trim().eq_ignore_ascii_case("BOOT").then_some(value)
    })?;
    let file = program.rsplit(['\\', '/', ':']).next()?;
    let code: String = file
        .split(';')
        .next()?
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .map(|character| character.to_ascii_uppercase())
        .collect();
    let (publisher, number) = code.split_at(code.find(|digit: char| digit.is_ascii_digit())?);
    let is_serial = publisher.len() >= 3
        && number.len() >= 5
        && number.chars().all(|digit| digit.is_ascii_digit());
    is_serial.then(|| format!("{publisher}-{number}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    const ROOT_SECTOR: u32 = 22;
    const CONFIG_SECTOR: u32 = 23;
    const CONFIG: &[u8] = b"BOOT = cdrom:\\SLES_123.45;1\r\nTCB = 4\r\n";

    fn directory_record(name: &[u8], sector: u32, size: u32) -> Vec<u8> {
        let mut record = vec![0; 33];
        record[0] = 33 + name.len() as u8;
        record[2..6].copy_from_slice(&sector.to_le_bytes());
        record[10..14].copy_from_slice(&size.to_le_bytes());
        record[32] = name.len() as u8;
        record.extend(name);
        record
    }

    fn cat_disc(files: &[&[u8]]) -> impl FnMut(u32) -> Result<Vec<u8>> {
        let mut descriptor = b"\x01CD001".to_vec();
        descriptor.resize(ROOT_DIRECTORY_RECORD, 0);
        descriptor.extend(directory_record(&[0], ROOT_SECTOR, SECTOR_SIZE as u32));
        let root = files
            .iter()
            .flat_map(|name| directory_record(name, CONFIG_SECTOR, CONFIG.len() as u32))
            .collect::<Vec<_>>();
        move |sector| {
            let mut data = match sector {
                VOLUME_DESCRIPTOR_SECTOR => descriptor.clone(),
                ROOT_SECTOR => root.clone(),
                CONFIG_SECTOR => CONFIG.to_vec(),
                _ => return Err("no such sector".into()),
            };
            data.resize(SECTOR_SIZE, 0);
            Ok(data)
        }
    }

    #[test]
    fn finds_the_boot_config_among_other_files() {
        let config = find_boot_config(cat_disc(&[b"MEOW.STR;1", b"SYSTEM.CNF;1"])).unwrap();
        assert_eq!(config.as_deref(), Some(CONFIG));
        assert_eq!(boot_serial(CONFIG).as_deref(), Some("SLES-12345"));
    }

    #[test]
    fn discs_without_a_boot_config_have_none() {
        let config = find_boot_config(cat_disc(&[b"PSX.EXE;1"])).unwrap();
        assert!(config.is_none());
        let not_a_file_system = find_boot_config(|_| Ok(vec![0; SECTOR_SIZE])).unwrap();
        assert!(not_a_file_system.is_none());
    }

    #[test]
    fn serials_survive_different_spellings() {
        let serial = |config: &str| boot_serial(config.as_bytes());
        assert_eq!(serial("BOOT=cdrom:sces_015.64"), Some("SCES-01564".into()));
        assert_eq!(
            serial("TCB = 4\nBOOT = cdrom:\\PAWS\\SLES_013.70;1 meow"),
            Some("SLES-01370".into())
        );
        assert_eq!(
            serial("BOOT = cdrom:\\LSP_990.110;1"),
            Some("LSP-990110".into())
        );
        assert_eq!(serial("BOOT = cdrom:\\MEOW.EXE;1"), None);
    }

    #[test]
    fn raw_sectors_lose_their_headers() {
        let raw_sector = |mode: u8, header_size: usize| {
            let mut sector = RAW_SECTOR_SYNC.to_vec();
            sector.extend([0, 2, 0, mode]);
            sector.resize(header_size, 0);
            sector.resize(2352, b'~');
            sector
        };
        for sector in [raw_sector(1, 16), raw_sector(2, 24)] {
            assert_eq!(sector_data(&sector).unwrap(), [b'~'; SECTOR_SIZE]);
        }
    }
}
