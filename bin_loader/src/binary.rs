use isa_core::{Address, Hart, RawInstruction, Section, SizeType};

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

    pub(crate) fn from_validated_bytes(bytes: Vec<u8>) -> Self {
        Self { bytes }
    }
}

impl Section for CodeSection {
    type Data = u8;

    fn vaddr(&self) -> Address {
        Hart::ENTRY_POINT
    }

    fn size(&self) -> SizeType {
        SizeType::try_from(self.bytes.len()).expect("code section size exceeds u16 limit")
    }

    fn data(&self) -> &[Self::Data] {
        &self.bytes
    }
}

pub struct DataSection {
    vaddr: Address,
    bytes: Vec<u8>,
}

impl DataSection {
    pub fn from_bytes(vaddr: Address, bytes: &[u8]) -> Self {
        SizeType::try_from(bytes.len()).expect("data section is too big");

        Self {
            vaddr,
            bytes: bytes.to_vec(),
        }
    }
}

impl Section for DataSection {
    type Data = u8;

    fn vaddr(&self) -> Address {
        self.vaddr
    }

    fn size(&self) -> SizeType {
        SizeType::try_from(self.bytes.len()).expect("data section size exceeds u16 limit")
    }

    fn data(&self) -> &[Self::Data] {
        &self.bytes
    }
}

pub struct UninitializedSection {
    vaddr: Address,
    size: SizeType,
}

impl UninitializedSection {
    pub fn new(vaddr: Address, size: SizeType) -> Self {
        Self { vaddr, size }
    }
}

impl Section for UninitializedSection {
    type Data = u8;

    fn vaddr(&self) -> Address {
        self.vaddr
    }

    fn size(&self) -> SizeType {
        self.size
    }

    fn data(&self) -> &[Self::Data] {
        &[]
    }
}

pub struct BinarySections {
    code: CodeSection,
    cdata: DataSection,
    smc: UninitializedSection,
    data: DataSection,
    mem: UninitializedSection,
    dbg: DataSection,
}

impl BinarySections {
    pub fn new(
        code: CodeSection,
        cdata: DataSection,
        smc: UninitializedSection,
        data: DataSection,
        mem: UninitializedSection,
        dbg: DataSection,
    ) -> Self {
        Self {
            code,
            cdata,
            smc,
            data,
            mem,
            dbg: DataSection { vaddr: 0, ..dbg },
        }
    }

    pub fn code(&self) -> &CodeSection {
        &self.code
    }

    pub fn cdata(&self) -> &DataSection {
        &self.cdata
    }

    pub fn smc(&self) -> &UninitializedSection {
        &self.smc
    }

    pub fn data(&self) -> &DataSection {
        &self.data
    }

    pub fn mem(&self) -> &UninitializedSection {
        &self.mem
    }

    pub fn dbg(&self) -> &DataSection {
        &self.dbg
    }
}

pub struct LoadedBinary {
    sections: BinarySections,
}

impl LoadedBinary {
    pub fn new(sections: BinarySections) -> Self {
        Self { sections }
    }

    pub fn sections(&self) -> &BinarySections {
        &self.sections
    }
}
