use isa_core::{
    Address, Hart, INSN_SIZE, Instruction, InstructionEncoder, Memory, Section, SizeType,
};

pub(crate) fn segment_capacities(starts: [Address; 5]) -> [Option<SizeType>; 5] {
    let mut capacities = [None; 5];
    let mut end = Memory::PERIPHERAL_START;
    for (start, capacity) in starts.into_iter().zip(&mut capacities).rev() {
        if start != 0 {
            *capacity = Some(end.saturating_sub(start));
            end = start;
        }
    }
    capacities
}

pub struct CodeSection {
    size: SizeType,
    bytes: Vec<u8>,
}

impl CodeSection {
    pub fn from_bytes(bytes: &[u8]) -> Self {
        let size = SizeType::try_from(bytes.len()).expect("code section is too big");
        assert!(bytes.len().is_multiple_of(INSN_SIZE), "wrong alignment");

        Self::from_validated_bytes(bytes.to_vec(), size)
    }

    pub fn from_instructions(instructions: &[Instruction]) -> Self {
        let byte_len = instructions.len() * INSN_SIZE;
        let size = SizeType::try_from(byte_len).expect("code section is too big");
        let mut bytes = Vec::with_capacity(byte_len);

        for instruction in instructions {
            let raw = InstructionEncoder::encode_instruction(instruction);
            bytes.extend_from_slice(&raw.to_be_bytes());
        }

        Self::from_validated_bytes(bytes, size)
    }

    pub(crate) fn from_validated_bytes(bytes: Vec<u8>, size: SizeType) -> Self {
        Self { size, bytes }
    }
}

impl Section for CodeSection {
    type Data = u8;

    fn vaddr(&self) -> Address {
        Hart::ENTRY_POINT
    }

    fn size(&self) -> SizeType {
        self.size
    }

    fn data(&self) -> &[Self::Data] {
        &self.bytes
    }
}

pub struct DataSection {
    vaddr: Address,
    size: SizeType,
    bytes: Vec<u8>,
}

impl DataSection {
    pub fn from_bytes(vaddr: Address, bytes: &[u8]) -> Self {
        let size = SizeType::try_from(bytes.len()).expect("data section is too big");

        Self {
            vaddr,
            size,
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
        self.size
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
        mut code: CodeSection,
        mut cdata: DataSection,
        mut smc: UninitializedSection,
        mut data: DataSection,
        mut mem: UninitializedSection,
        dbg: DataSection,
    ) -> Self {
        let starts = [code.vaddr(), cdata.vaddr, smc.vaddr, data.vaddr, mem.vaddr];
        let sizes = [
            &mut code.size,
            &mut cdata.size,
            &mut smc.size,
            &mut data.size,
            &mut mem.size,
        ];
        
        for (size, capacity) in sizes.into_iter().zip(segment_capacities(starts)) {
            if let Some(capacity) = capacity {
                // Keep invalid ranges visible to the memory loader for in-memory binaries.
                *size = capacity.max(*size).max(1);
            }
        }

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
