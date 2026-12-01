use isa_core::{Address, RawInstruction, SizeType};

use crate::raw::RawBinaryHeader;

pub trait Section {
    type Data;
    fn size(&self) -> SizeType;
    fn data(&self) -> &[Self::Data];
}

pub struct CodeSection {
    bytes: Vec<u8>,
}

impl CodeSection {
    pub fn from_bytes(bytes: &[u8]) -> Self {
        SizeType::try_from(bytes.len()).expect("code section is too big");
        assert!(
            bytes.len().is_multiple_of(size_of::<RawInstruction>()),
            "wrong alignment"
        );

        Self::from_validated_bytes(bytes.to_vec())
    }

    /// Takes ownership of bytes whose size and alignment were already validated.
    pub(crate) fn from_validated_bytes(bytes: Vec<u8>) -> Self {
        Self { bytes }
    }
}

impl Section for CodeSection {
    type Data = u8;

    fn size(&self) -> SizeType {
        SizeType::try_from(self.bytes.len()).expect("code section size exceeds u16 limit")
    }

    fn data(&self) -> &[Self::Data] {
        &self.bytes
    }
}

pub struct DataSection {
    bytes: Vec<u8>,
}

impl DataSection {
    pub fn from_bytes(bytes: &[u8]) -> Self {
        // The header validates the size and alignment before the section is read
        SizeType::try_from(bytes.len()).expect("data section is too big");

        Self {
            bytes: bytes.iter().copied().collect(),
        }
    }
}

impl Section for DataSection {
    type Data = u8;

    fn size(&self) -> SizeType {
        SizeType::try_from(self.bytes.len()).expect("data section size exceeds u16 limit")
    }

    fn data(&self) -> &[Self::Data] {
        &self.bytes
    }
}

pub struct VirtualLayout {
    cdata: Address,
    smc: Address,
    data: Address,
    mem: Address,
}

impl VirtualLayout {
    pub fn new(cdata: Address, smc: Address, data: Address, mem: Address) -> Self {
        Self {
            cdata,
            smc,
            data,
            mem,
        }
    }

    pub fn from_raw_header(header: &RawBinaryHeader) -> Self {
        Self {
            cdata: header.cdata,
            smc: header.smc,
            data: header.data,
            mem: header.mem,
        }
    }

    pub fn cdata(&self) -> Address {
        self.cdata
    }

    pub fn smc(&self) -> Address {
        self.smc
    }

    pub fn data(&self) -> Address {
        self.data
    }

    pub fn mem(&self) -> Address {
        self.mem
    }
}

pub struct BinarySections {
    code: CodeSection,
    cdata: DataSection,
    data: DataSection,
    dbg: DataSection,
}

impl BinarySections {
    pub fn new(code: CodeSection, cdata: DataSection, data: DataSection, dbg: DataSection) -> Self {
        Self {
            code,
            cdata,
            data,
            dbg,
        }
    }

    pub fn code(&self) -> &CodeSection {
        &self.code
    }

    pub fn cdata(&self) -> &DataSection {
        &self.cdata
    }

    pub fn data(&self) -> &DataSection {
        &self.data
    }

    pub fn dbg(&self) -> &DataSection {
        &self.dbg
    }
}

pub struct LoadedBinary {
    sections: BinarySections,
    layout: VirtualLayout,
}

impl LoadedBinary {
    pub fn new(sections: BinarySections, layout: VirtualLayout) -> Self {
        Self { sections, layout }
    }

    pub fn sections(&self) -> &BinarySections {
        &self.sections
    }

    pub fn layout(&self) -> &VirtualLayout {
        &self.layout
    }
}
