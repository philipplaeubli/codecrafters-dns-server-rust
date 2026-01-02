use std::collections::HashMap;

use bytes::{Buf, BytesMut};

#[derive(Default, Debug)]
pub struct HeaderSection {
    pub id: u16,    // packet identifier, response packets must reply with the same id (UDP)
    pub qr: u8,     // query / response -> query (0) or response (1)
    pub opcode: u8, // operation code -> query (0), inverse query (1), status request (2)
    pub aa: u8,
    pub tc: u8,
    pub rd: u8,
    pub ra: u8,
    pub z: u8,
    pub rcode: u8,
    pub qdcount: u16, // number of questions
    pub ancount: u16, // number of answers
    pub nscount: u16,
    pub arcount: u16,
}

#[derive(Debug, Clone)]
pub struct QuestionSection {
    pub labels: Vec<LabelInformation>,
    pub qtype: u16,
    pub qclass: u16,
}

pub struct ResourceRecord {
    pub name: Vec<LabelInformation>,
    pub rtype: u16,
    pub rclass: u16,
    pub ttl: u32,
    pub rlength: u16,
    pub rdata: Vec<u8>,
}

pub struct AnswerSection {
    pub records: Vec<ResourceRecord>,
}

impl ResourceRecord {
    pub fn encode(&self, buffer: &mut BytesMut) {
        encode_labels(buffer, &self.name);

        // encode the resource record type, class, TTL, and length
        buffer.extend_from_slice(&self.rtype.to_be_bytes());
        buffer.extend_from_slice(&self.rclass.to_be_bytes());
        buffer.extend_from_slice(&self.ttl.to_be_bytes());
        buffer.extend_from_slice(&self.rlength.to_be_bytes());

        // encode the resource record data
        buffer.extend_from_slice(&self.rdata);
    }
}

impl AnswerSection {
    pub fn encode(&self, buffer: &mut BytesMut) {
        for record in &self.records {
            record.encode(buffer);
        }
    }
}

impl QuestionSection {
    pub fn encode(&self, buffer: &mut BytesMut) {
        encode_labels(buffer, &self.labels);

        // encode the question type and class
        buffer.extend_from_slice(&self.qtype.to_be_bytes());
        buffer.extend_from_slice(&self.qclass.to_be_bytes());
    }
}

impl HeaderSection {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn encode(&self, buffer: &mut BytesMut) {
        buffer.extend_from_slice(&self.id.to_be_bytes());

        // prepare the bit flags (bit packing like it's 1992)

        // This is the spec (of the first byte)
        //    +---+---------------+---+---+---+
        //    |QR |     OPCODE    |AA |TC |RD |
        //    +---+---+---+---+---+---+---+---+
        //    | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
        //    +---+---+---+---+---+---+---+---+
        //
        // bit operation example: QR (1 Bit) = 1:
        //    +---+---+---+---+---+---+---+---+
        //    | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 1 |  qr = 1
        //    +---+---+---+---+---+---+---+---+
        // -> left shift by 7 bits to it's place
        //    +---+---------------+---+---+---+
        //    |QR |     OPCODE    |AA |TC |RD |
        //    +---+---+---+---+---+---+---+---+
        //    | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |  qr = 1
        //    +---+---+---+---+---+---+---+---+
        //
        // bit operation example: OPCODE (4 Bits) = 15:
        //    +---+---+---+---+---+---+---+---+
        //    | 0 | 0 | 0 | 0 | 1 | 1 | 1 | 1 |  opcode = 15
        //    +---+---+---+---+---+---+---+---+
        // -> left shift by 3 bits to it's place
        //    +---+---------------+---+---+---+
        //    |QR |     OPCODE    |AA |TC |RD |
        //    +---+---+---+---+---+---+---+---+
        //    | 0 | 1 | 1 | 1 | 1 | 0 | 0 | 0 |  qr = 1
        //    +---+---+---+---+---+---+---+---+
        //
        //
        // Then we combine/pack the two bytes into one byte with a bitwise OR operation
        //    +---+---+---+---+---+---+---+---+
        //    | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |  = qr=1
        //    +---+---+---+---+---+---+---+---+
        // OR | 0 | 1 | 1 | 1 | 1 | 0 | 0 | 0 |  = opcode=15
        //    +---+---+---+---+---+---+---+---+
        //    |QR |     OPCODE    |AA |TC |RD |
        //  = | 1 | 1 | 1 | 1 | 1 | 0 | 0 | 0 |  = first two flags where they need to be
        //    +---+---+---+---+---+---+---+---+

        // first flag byte:
        // qr is only one bit, so we shift it to the left by 7 bits
        // opcode is four bits, so we shift it to the left by 3 bits
        // aa is one bit, so we shift it to the left by 2 bits
        // tc is one bit, so we shift it to the left by 1 bit
        // rd is one bit and we have one bit left, so no need to shift.
        // -> filled the whole first byte (8 bits) with all values!
        let first_flag_byte =
            (self.qr << 7) | (self.opcode << 3) | (self.aa << 2) | (self.tc << 1) | self.rd;

        // second flag byte:
        // ra is one bit, so we shift it to the left by 7 bits
        // z is three bits, so we shift it to the left by 4 bits
        // rcode is four bits, as we have four bits left, no need to shift.
        // -> filled the whole second byte (8 bits) with all values!
        let second_flag_byte = (self.ra << 7) | (self.z << 4) | self.rcode;

        buffer.extend_from_slice(&[first_flag_byte]);
        buffer.extend_from_slice(&[second_flag_byte]);

        buffer.extend_from_slice(&self.qdcount.to_be_bytes());
        buffer.extend_from_slice(&self.ancount.to_be_bytes());
        buffer.extend_from_slice(&self.nscount.to_be_bytes());
        buffer.extend_from_slice(&self.arcount.to_be_bytes());

        println!("header length: {:?}", buffer.len());
    }

    pub fn decode(buf: &mut BytesMut) -> HeaderSection {
        let id = buf.get_u16();

        let first_flag_byte = buf.get_u8();
        let _second_flag_byte = buf.get_u8();
        let qdcount = buf.get_u16();
        let ancount = buf.get_u16();
        let _rr_count = buf.get_u16();
        let _arr_count = buf.get_u16();

        // alright, bit operations again!
        // First we need to shift the opcode back to the right by 3 bits
        // Afterwards we "mask" the bits, as we are only interested in the last four bits -> Mask == AND , our mask is 0x0F -> 00001111
        let opcode = (first_flag_byte >> 3) & 0x0F;
        // rd, no shifting needed, and as it is only one bit, our bitmask is 00000001 (0x01 in hex)
        let rd = first_flag_byte & 0x01;

        let mut result = HeaderSection::new();
        result.id = id;
        result.opcode = opcode;
        result.rd = rd;
        result.qdcount = qdcount;
        result.ancount = ancount;
        if opcode == 0 {
            result.rcode = 0;
        } else {
            result.rcode = 4;
        }
        result
    }
}

fn encode_labels(buffer: &mut BytesMut, labels: &[LabelInformation]) {
    for label_info in labels {
        buffer.extend_from_slice(&[label_info.label.len() as u8]);
        buffer.extend_from_slice(label_info.label.as_bytes());
    }
    // append a null byte to terminate the label
    buffer.extend_from_slice(&[0]);
}
#[derive(Debug)]
pub struct QuestionResponse {
    pub question: QuestionSection,
    pub offset: usize,
}
#[derive(Debug, Clone)]
pub struct LabelInformation {
    pub offset: usize,
    pub label: String,
}
pub fn read_question(
    buffer: &mut BytesMut,
    mut offset: usize,
    lookup: &mut HashMap<usize, Vec<LabelInformation>>,
) -> QuestionResponse {
    let labels: Vec<LabelInformation> = read_labels(buffer, &mut offset, lookup);

    let qtype = buffer.get_u16();
    offset += 2;
    let qclass = buffer.get_u16();
    offset += 2;

    let question = QuestionSection {
        labels,
        qtype,
        qclass,
    };
    QuestionResponse { question, offset }
}

fn read_labels(
    buffer: &mut BytesMut,
    offset: &mut usize,
    lookup: &mut HashMap<usize, Vec<LabelInformation>>,
) -> Vec<LabelInformation> {
    let mut labels = Vec::new();

    loop {
        let label_length = buffer[0];

        if label_length == 0x00 {
            buffer.advance(1);
            *offset += 1;
            break;
        }

        let first_two_bits = label_length & 0b1100_0000;
        let is_pointer = first_two_bits == 0b1100_0000;

        if is_pointer {
            let pointer_address = u16::from_be_bytes([buffer[0] & 0b0011_1111, buffer[1]]) as usize;
            println!("Pointer address: {}", pointer_address);

            // Get the chain from the pointer and add it to our labels
            let pointer_labels = lookup.get(&pointer_address).unwrap().clone();
            labels.extend(pointer_labels);

            buffer.advance(2);
            *offset += 2;
            break;
        } else {
            let label =
                String::from_utf8_lossy(&buffer[1..(label_length as usize) + 1]).to_string();

            labels.push(LabelInformation {
                offset: *offset,
                label,
            });

            let advance = 1 + (label_length as usize);
            buffer.advance(advance);
            *offset += advance;
        }
    }
    // populate the lookup - store the TAIL from each offset
    for (i, label_info) in labels.iter().enumerate() {
        let label_offset = label_info.offset;
        if !lookup.contains_key(&label_offset) {
            lookup.insert(label_offset, labels[i..].to_vec());
            println!(
                "inserted at offset {} labels {}",
                label_offset,
                labels[i..]
                    .iter()
                    .map(|f| f.label.clone())
                    .collect::<Vec<String>>()
                    .join(" >> ")
            );
        }
    }
    labels
}

pub struct DNSMessage {
    pub header: HeaderSection,
    pub questions: Vec<QuestionSection>,
    pub answers: Vec<AnswerSection>,
}

impl DNSMessage {
    pub fn encode(&mut self, fake_answer: bool) -> BytesMut {
        let mut buffer = BytesMut::new();

        self.header.qr = 1;

        self.header.ancount = self.questions.len() as u16;

        self.header.encode(&mut buffer);

        for question in &self.questions {
            question.encode(&mut buffer);
        }

        if fake_answer {
            for question in &self.questions {
                let answer_section = AnswerSection {
                    records: vec![ResourceRecord {
                        name: question
                            .labels
                            .iter()
                            .map(|label_info| {
                                let label = label_info.label.clone();
                                let offset = label_info.offset;

                                LabelInformation { label, offset }
                            })
                            .collect(),
                        rtype: 1,
                        rclass: 1,
                        ttl: 3600,
                        rdata: vec![192, 168, 1, 1],
                        rlength: 4,
                    }],
                };
                answer_section.encode(&mut buffer);
            }
        } else {
            for answer in &self.answers {
                answer.encode(&mut buffer);
            }
        }
        buffer
    }

    pub fn decode(buffer: &mut BytesMut) -> Self {
        let header = HeaderSection::decode(buffer);
        let mut label_lookup: HashMap<usize, Vec<LabelInformation>> = HashMap::new();

        let mut questions = Vec::new();
        let mut buffer_position = 12;
        for _ in 0..header.qdcount {
            let q = read_question(buffer, buffer_position, &mut label_lookup);

            buffer_position = q.offset;
            questions.push(q.question);
        }
        let mut answers = Vec::new();
        println!("Parsing Answer Section with an count of {}", header.ancount);
        for _ in 0..header.ancount {
            let labels = read_labels(buffer, &mut buffer_position, &mut label_lookup);
            println!("Parsed Labels for Answer Section: {:?}", labels);
            let answer_type = buffer.get_u16();
            let answer_class = buffer.get_u16();
            let answer_ttl = buffer.get_u32();
            let answer_len = buffer.get_u16();
            buffer_position += 14;

            // Read the actual RDATA (e.g., 4 bytes for an A record = IPv4 address)
            let mut rdata = vec![0u8; answer_len as usize];
            rdata.copy_from_slice(&buffer[..answer_len as usize]);
            buffer.advance(answer_len as usize);
            buffer_position += answer_len as usize;

            println!("Parsed RDATA: {:?}", rdata);

            answers.push(AnswerSection {
                records: vec![ResourceRecord {
                    name: labels,
                    rtype: answer_type,
                    rclass: answer_class,
                    ttl: answer_ttl,
                    rdata: rdata,
                    rlength: answer_len,
                }],
            });
        }
        DNSMessage {
            header,
            questions,
            answers: answers,
        }
    }
    pub fn encode_query(&self) -> BytesMut {
        let mut buffer = BytesMut::new();

        // Encode header (don't modify qr - keep it as 0 for query)
        self.header.encode(&mut buffer);

        for question in &self.questions {
            question.encode(&mut buffer);
        }

        buffer
    }
}
