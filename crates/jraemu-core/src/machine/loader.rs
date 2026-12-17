//! Prepare the memory and arguments seen at the native ARM body entry.
//! This models the verified initializers without embedding platform machine code.

use crate::error::{JraError, Result};
use crate::format::eda::{Layout, Module};

#[derive(Debug)]
pub struct LoadedModule {
    /// Address of the first prefix word, eight bytes before the body.
    pub base: u32,
    /// Prefix followed by the relocated code and data.
    pub bytes: Vec<u8>,
    pub pc: u32,
    /// r0 (shell), r1 (initializer-dependent), r2 (module output pointer).
    pub arguments: [u32; 3],
}

/// Map at a caller-selected body address. The prefix holds the loader marker
/// and helper pointer. The original allocation and initializer are not retained.
pub fn load(
    module: &Module<'_>,
    body_address: u32,
    shell: u32,
    helper: u32,
    output: u32,
) -> Result<LoadedModule> {
    if module.callback() != 0 {
        return Err(JraError::Unsupported(format!(
            "pre-entry callback at {:#x} requires ARM execution",
            module.callback()
        )));
    }
    let invalid = || JraError::Decode("invalid ARM image address range".into());
    let base = body_address.checked_sub(8).ok_or_else(invalid)?;
    let size = u32::try_from(module.body().len()).map_err(|_| invalid())?;
    if !body_address.is_multiple_of(4) || body_address.checked_add(size - 1).is_none() {
        return Err(invalid());
    }
    let mut bytes = Vec::with_capacity(module.body().len().checked_add(8).ok_or_else(invalid)?);
    bytes.extend(1u32.to_le_bytes());
    bytes.extend(helper.to_le_bytes());
    bytes.extend_from_slice(module.body());
    for offset in module.relocations() {
        let pos = 8 + offset as usize;
        let slot = &mut bytes[pos..pos + 4];
        let value = u32::from_le_bytes(slot[..].try_into().unwrap());
        slot.copy_from_slice(&value.wrapping_add(body_address).to_le_bytes());
    }
    let r1 = if module.layout() == Layout::Packed {
        0
    } else {
        helper
    };
    Ok(LoadedModule {
        base,
        bytes,
        pc: body_address,
        arguments: [shell, r1, output],
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::format::eda::MAGIC;

    #[test]
    fn relocates_pointer_words_in_order_and_preserves_thumb_bit() {
        let data: Vec<_> = [
            u32::from_le_bytes(MAGIC),
            0x94,
            12,
            2,
            0,
            0,
            5,
            0xfffffff0,
            4,
            8,
        ]
        .into_iter()
        .flat_map(u32::to_le_bytes)
        .collect();
        let m = Module::parse(&data).unwrap();
        for address in [0x1000, 0x2000] {
            let image = load(&m, address, 2, 3, 4).unwrap();
            assert_eq!(image.base, address - 8);
            assert_eq!(image.pc, address);
            assert_eq!(image.arguments, [2, 0, 4]);
            let expected: Vec<_> = [1, 3, 0, address + 5, address - 16]
                .into_iter()
                .flat_map(u32::to_le_bytes)
                .collect();
            assert_eq!(image.bytes, expected);
        }
        for address in [0, 9, 0xffff_fffc] {
            assert!(load(&m, address, 2, 3, 4).is_err());
        }
    }

    #[test]
    fn embedded_initializer_preserves_helper_and_requires_callback_handling() {
        let mut data = vec![0; 0x9c];
        for (pos, word) in [
            (0, 0xe92d41f0u32),
            (4, 0xe1a05000),
            (8, 0xe59f0070),
            (0x7c, 0xe12fff1c),
            (0x80, 0x98),
            (0x84, 4),
        ] {
            data[pos..pos + 4].copy_from_slice(&word.to_le_bytes());
        }
        let image = load(&Module::parse(&data).unwrap(), 0x5000, 2, 3, 4).unwrap();
        assert_eq!(image.arguments, [2, 3, 4]);
        data[0x8c] = 1;
        assert!(matches!(
            load(&Module::parse(&data).unwrap(), 0x5000, 2, 3, 4),
            Err(JraError::Unsupported(_))
        ));
    }
}
