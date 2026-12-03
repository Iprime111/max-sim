mod binary;
mod isa;
mod memory;

use std::error::Error;

use bin_loader::BinaryReader;
use sim::{Events, Sim};

const CODE: u16 = 0x0004;
const CDATA: u16 = 0x1000;
const SMC: u16 = 0x2000;
const DATA: u16 = 0x3000;
const MEM: u16 = 0x4000;
const HALT: u32 = 0xc000_0001;

#[derive(Clone, Copy)]
struct Header {
    code_sz: u16,
    cdata: u16,
    cdata_sz: u16,
    smc: u16,
    data: u16,
    data_sz: u16,
    mem: u16,
    dbg_sz: u16,
}

impl Default for Header {
    fn default() -> Self {
        Self {
            code_sz: 4,
            cdata: CDATA,
            cdata_sz: 0,
            smc: SMC,
            data: DATA,
            data_sz: 0,
            mem: MEM,
            dbg_sz: 0,
        }
    }
}

impl Header {
    fn fields(self) -> [u16; 8] {
        [
            self.code_sz,
            self.cdata,
            self.cdata_sz,
            self.smc,
            self.data,
            self.data_sz,
            self.mem,
            self.dbg_sz,
        ]
    }
}

fn image(header: Header, code: &[u32], cdata: &[u8], data: &[u8], dbg: &[u8]) -> Vec<u8> {
    let mut bytes = b"Toy1".to_vec();
    bytes.extend(header.fields().into_iter().flat_map(u16::to_be_bytes));
    bytes.extend(code.iter().copied().flat_map(u32::to_be_bytes));
    bytes.extend(cdata);
    bytes.extend(data);
    bytes.extend(dbg);
    bytes
}

async fn load_and_map(bytes: Vec<u8>) -> Result<Sim, Box<dyn Error>> {
    let binary = BinaryReader::from_bytes(bytes).load().await?;
    Ok(Sim::new(&binary, Events::new())?)
}

async fn machine(code: &[u32]) -> Sim {
    let header = Header {
        code_sz: u16::try_from(size_of_val(code)).unwrap(),
        cdata_sz: 2,
        data_sz: 2,
        ..Header::default()
    };
    load_and_map(image(header, code, &[0x12, 0x34], &[0x56, 0x78], &[]))
        .await
        .expect("valid ToyMachine test program")
}

const fn rrri(opcode: u8, rd: u8, rs1: u8, rs2: u8, imm: u16) -> u32 {
    ((opcode as u32) << 28)
        | ((rd as u32) << 24)
        | ((rs1 as u32) << 20)
        | ((rs2 as u32) << 16)
        | imm as u32
}
