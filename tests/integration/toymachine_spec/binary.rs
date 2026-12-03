use std::io::ErrorKind;

use bin_loader::{BinaryReader, BinaryReaderError, BinaryWriter, RawBinaryHeaderError};
use isa_core::{BranchOutcome, Register, Section};
use sim::{Events, Sim};

use super::{CDATA, CODE, DATA, HALT, Header, MEM, SMC, image, load_and_map};

#[tokio::test]
async fn loads_sections_in_file_order_and_starts_at_0x0004() {
    let header = Header {
        cdata_sz: 2,
        data_sz: 2,
        dbg_sz: 3,
        ..Header::default()
    };
    let bytes = image(header, &[HALT], &[0x12, 0x34], &[0x56, 0x78], b"dbg");
    let binary = BinaryReader::from_bytes(&bytes).load().await.unwrap();
    assert_eq!(binary.sections().dbg().data(), b"dbg");

    let mut sim = load_and_map(bytes).await.unwrap();
    let context = sim.context();
    assert_eq!(context.hart().pc(), CODE);
    {
        let memory = context.memory();
        assert_eq!(memory.fetch_instruction(CODE), Ok(HALT));
        assert_eq!(memory.load_u16(CDATA), Ok(0x1234));
        assert_eq!(memory.load_u16(DATA), Ok(0x5678));
        assert_eq!(memory.load_u16(SMC), Ok(0));
        assert_eq!(memory.load_u16(MEM), Ok(0));
    }
    assert_eq!(sim.sim_step().unwrap(), BranchOutcome::Halt);
}

#[tokio::test]
async fn rejects_wrong_magic_and_every_truncated_header() {
    let mut bytes = image(Header::default(), &[HALT], &[], &[], &[]);
    for len in 0..20 {
        assert!(matches!(
            BinaryReader::from_bytes(&bytes[..len]).load().await,
            Err(BinaryReaderError::FileTooSmall(actual)) if actual == len
        ));
    }

    bytes[3] = b'2';
    assert!(matches!(
        BinaryReader::from_bytes(bytes).load().await,
        Err(BinaryReaderError::InvalidHeader(
            RawBinaryHeaderError::InvalidMagic(magic)
        )) if magic == *b"Toy2"
    ));
}

#[tokio::test]
async fn rejects_a_truncated_code_cdata_data_or_debug_payload() {
    let header = Header {
        cdata_sz: 2,
        data_sz: 2,
        dbg_sz: 3,
        ..Header::default()
    };
    let bytes = image(header, &[HALT], &[0x12, 0x34], &[0x56, 0x78], b"dbg");
    for (name, len) in [("code", 23), ("cdata", 25), ("data", 27), ("dbg", 30)] {
        let result = BinaryReader::from_bytes(&bytes[..len]).load().await;
        assert!(
            matches!(result, Err(BinaryReaderError::FileReadError(error)) if error.kind() == ErrorKind::UnexpectedEof),
            "{name}"
        );
    }
}

#[tokio::test]
async fn rejects_zero_or_non_aligned_code_size() {
    for code_sz in [0, 1, 2, 3, 5] {
        let header = Header {
            code_sz,
            ..Header::default()
        };
        assert!(matches!(
            BinaryReader::from_bytes(image(header, &[HALT], &[], &[], &[]))
                .load()
                .await,
            Err(BinaryReaderError::InvalidHeader(
                RawBinaryHeaderError::InvalidCodeSize(size)
            )) if size == code_sz
        ));
    }
}

#[tokio::test]
async fn rejects_payload_for_an_absent_cdata_or_data_segment() {
    let cdata_absent = Header {
        cdata: 0,
        cdata_sz: 2,
        ..Header::default()
    };
    let data_absent = Header {
        data: 0,
        data_sz: 2,
        ..Header::default()
    };
    assert!(matches!(
        BinaryReader::from_bytes(image(cdata_absent, &[HALT], &[1, 2], &[], &[]))
            .load()
            .await,
        Err(BinaryReaderError::InvalidHeader(
            RawBinaryHeaderError::EmptyCdataHasNonZeroSize(2)
        ))
    ));
    assert!(matches!(
        BinaryReader::from_bytes(image(data_absent, &[HALT], &[], &[1, 2], &[]))
            .load()
            .await,
        Err(BinaryReaderError::InvalidHeader(
            RawBinaryHeaderError::EmptyDataHasNonZeroSize(2)
        ))
    ));
}

#[tokio::test]
async fn rejects_non_increasing_or_out_of_range_segment_addresses() {
    let header = Header::default();
    let cases = [
        Header {
            smc: CDATA,
            ..header
        },
        Header {
            data: SMC,
            ..header
        },
        Header {
            mem: DATA,
            ..header
        },
        Header {
            smc: CDATA - 1,
            ..header
        },
        Header {
            data: SMC - 1,
            ..header
        },
        Header {
            mem: DATA - 1,
            ..header
        },
        Header {
            cdata: 0,
            smc: CODE,
            ..header
        },
        Header {
            smc: 0,
            data: CDATA - 1,
            ..header
        },
        Header {
            mem: 0xf000,
            ..header
        },
    ];
    for invalid in cases {
        let result = BinaryReader::from_bytes(image(invalid, &[HALT], &[], &[], &[]))
            .load()
            .await;
        assert!(
            matches!(
                result,
                Err(BinaryReaderError::InvalidHeader(
                    RawBinaryHeaderError::InvalidSegmentStart { .. }
                ))
            ),
            "header {:?}",
            invalid.fields()
        );
    }
}

#[tokio::test]
async fn rejects_payload_larger_than_its_memory_segment() {
    let header = Header::default();
    let cases = [
        (
            "code",
            Header {
                cdata: CODE + 3,
                ..header
            },
        ),
        (
            "cdata",
            Header {
                cdata_sz: 2,
                smc: CDATA + 1,
                ..header
            },
        ),
        (
            "data",
            Header {
                data_sz: 2,
                mem: DATA + 1,
                ..header
            },
        ),
        (
            "code before SMC",
            Header {
                cdata: 0,
                smc: CODE + 3,
                ..header
            },
        ),
        (
            "data before peripherals",
            Header {
                data: 0xefff,
                data_sz: 2,
                mem: 0,
                ..header
            },
        ),
    ];
    for (name, invalid) in cases {
        let result = BinaryReader::from_bytes(image(
            invalid,
            &[HALT],
            &b"cd"[..usize::from(invalid.cdata_sz)],
            &b"dt"[..usize::from(invalid.data_sz)],
            &[],
        ))
        .load()
        .await;
        assert!(
            matches!(
                result,
                Err(BinaryReaderError::InvalidHeader(
                    RawBinaryHeaderError::CodeSizeTooBig(..)
                        | RawBinaryHeaderError::CdataSizeTooBig(..)
                        | RawBinaryHeaderError::DataSizeTooBig(..)
                ))
            ),
            "expected a capacity error for {name}"
        );
    }
}

#[tokio::test]
async fn accepts_payload_that_fills_each_memory_segment() {
    let header = Header {
        cdata: 0x0008,
        cdata_sz: 2,
        smc: 0x000a,
        data: 0x000c,
        data_sz: 2,
        mem: 0x000e,
        ..Header::default()
    };
    let mut sim = load_and_map(image(header, &[HALT], b"cd", b"dt", &[]))
        .await
        .unwrap();
    assert_eq!(sim.sim_step().unwrap(), BranchOutcome::Halt);
}

#[tokio::test]
async fn runs_code_when_optional_segments_are_absent() {
    let header = Header::default();
    let cases = [
        ("CDATA", Header { cdata: 0, ..header }),
        ("SMC", Header { smc: 0, ..header }),
        ("DATA", Header { data: 0, ..header }),
        ("MEM", Header { mem: 0, ..header }),
        (
            "all optional segments",
            Header {
                cdata: 0,
                smc: 0,
                data: 0,
                mem: 0,
                ..header
            },
        ),
    ];
    let mut failures = Vec::new();
    for (absent, header) in cases {
        match load_and_map(image(header, &[HALT], &[], &[], &[])).await {
            Ok(mut sim) => assert_eq!(sim.sim_step().unwrap(), BranchOutcome::Halt, "{absent}"),
            Err(error) => failures.push(format!("{absent}: {error}")),
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[tokio::test]
async fn accepts_cdata_payload_with_smc_absent() {
    let header = Header {
        cdata_sz: 2,
        smc: 0,
        ..Header::default()
    };
    let mut sim = load_and_map(image(header, &[HALT], b"cd", &[], &[]))
        .await
        .expect("CDATA extends to DATA when SMC is absent");
    assert_eq!(sim.context().memory().load_u16(CDATA), Ok(0x6364));
    assert_eq!(sim.sim_step().unwrap(), BranchOutcome::Halt);
}

#[tokio::test]
async fn accepts_data_payload_with_mem_absent() {
    let header = Header {
        data_sz: 2,
        mem: 0,
        ..Header::default()
    };
    let mut sim = load_and_map(image(header, &[HALT], &[], b"dt", &[]))
        .await
        .expect("DATA extends to peripheral memory when MEM is absent");
    assert_eq!(sim.context().memory().load_u16(DATA), Ok(0x6474));
    assert_eq!(sim.sim_step().unwrap(), BranchOutcome::Halt);
}

#[tokio::test]
async fn reads_and_writes_the_big_endian_file_format() {
    let bytes = [
        b'T', b'o', b'y', b'1', 0x00, 0x04, 0x10, 0x00, 0x00, 0x02, 0x20, 0x00, 0x30, 0x00, 0x00,
        0x03, 0x40, 0x00, 0x00, 0x01, 0xc1, 0x00, 0x00, 0x01, 0x12, 0x34, 0x56, 0x78, 0x9a, 0xdb,
    ];
    let binary = BinaryReader::from_bytes(bytes).load().await.unwrap();
    assert_eq!(binary.sections().dbg().data(), &[0xdb]);
    let written = BinaryWriter::to_bytes().save(&binary).await.unwrap();
    assert_eq!(written.as_slice(), bytes);

    let mut sim = Sim::new(&binary, Events::new()).unwrap();
    let context = sim.context();
    assert_eq!(context.memory().load_u16(CDATA), Ok(0x1234));
    assert_eq!(context.memory().load_u16(DATA + 1), Ok(0x789a));
    assert_eq!(sim.sim_step().unwrap(), BranchOutcome::Halt);
    assert_eq!(context.hart().read_register(Register::R1), 0x0008);
}

#[tokio::test]
async fn rejects_trailing_bytes_after_the_declared_sections() {
    let header = Header {
        dbg_sz: 3,
        ..Header::default()
    };
    let mut bytes = image(header, &[HALT], &[], &[], b"dbg");
    bytes.push(0xff);
    assert!(matches!(
        BinaryReader::from_bytes(bytes).load().await,
        Err(BinaryReaderError::TrailingBytes)
    ));
}
