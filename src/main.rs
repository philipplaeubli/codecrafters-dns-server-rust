use std::net::UdpSocket;

use bytes::BytesMut;

#[derive(Default, Debug)]
struct HeaderSection {
    id: u16,    // packet identifier, response packets must reply with the same id (UDP)
    qr: u8,     // query / response -> query (0) or response (1)
    opcode: u8, // operation code -> query (0), inverse query (1), status request (2)
    aa: u8,
    tc: u8,
    rd: u8,
    ra: u8,
    z: u8,
    rcode: u8,
    qdcount: u16, // number of questions
    ancount: u16, // number of answers
    nscount: u16,
    arcount: u16,
}

struct QuestionSection {
    labels: Vec<String>,
    qtype: u16,
    qclass: u16,
}

struct ResourceRecord {
    name: Vec<String>,
    rtype: u16,
    rclass: u16,
    ttl: u32,
    rlength: u16,
    rdata: Vec<u8>,
}

struct AnswerSection {
    records: Vec<ResourceRecord>,
}

fn encode_labels(buffer: &mut BytesMut, labels: &[String]) {
    for label in labels {
        buffer.extend_from_slice(&[label.len() as u8]);
        buffer.extend_from_slice(label.as_bytes());
    }
    // append a null byte to terminate the label
    buffer.extend_from_slice(&[0]);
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

    fn decode(buf: &[u8]) -> HeaderSection {
        let id = u16::from_be_bytes([buf[0], buf[1]]);
        let first_flag_byte = &buf[2];
        // alright, bit operatiosn again!
        // First we need to shift the opcode back to the right by 3 bits
        // Afterwards we "mask" the bits, as we are only interested in the last four bits -> Mask == AND , our mask is 0x0F -> 00001111
        let opcode = (first_flag_byte >> 3) & 0x0F;
        println!("opcode: {:?}", opcode);
        // rd, no shifting needed, and as it is only one bit, our bitmask is 00000001 (0x01 in hex)
        let rd = first_flag_byte & 0x01;
        let mut result = HeaderSection::new();
        result.id = id;
        result.opcode = opcode;
        result.rd = rd;
        if opcode == 0 {
            result.rcode = 0;
        } else {
            result.rcode = 4;
        }
        result
    }
}

fn main() {
    let udp_socket = UdpSocket::bind("127.0.0.1:2053").expect("Failed to bind to address");
    let mut buf = [0; 512];

    loop {
        match udp_socket.recv_from(&mut buf) {
            Ok((size, source)) => {
                println!("Received {} bytes from {}", size, source);

                let incoming_header_data = HeaderSection::decode(&buf[..12]);

                let mut response = BytesMut::new();
                let domain_name = "codecrafters.io";
                let labels: Vec<String> = domain_name
                    .split('.')
                    .map(|label| label.to_string())
                    .collect();
                let question = QuestionSection {
                    labels: labels.clone(),
                    qtype: 1,
                    qclass: 1,
                };

                let mut header = HeaderSection::new();
                header.id = incoming_header_data.id;
                header.qr = 1;
                header.opcode = incoming_header_data.opcode;
                header.rd = incoming_header_data.rd;
                header.rcode = incoming_header_data.rcode;
                header.qdcount = 1;
                header.ancount = 1;

                let answer_section = AnswerSection {
                    records: vec![ResourceRecord {
                        name: labels.clone(),
                        rtype: 1,
                        rclass: 1,
                        ttl: 3600,
                        rdata: vec![192, 168, 1, 1],
                        rlength: 4,
                    }],
                };

                header.encode(&mut response);

                // encode the question
                question.encode(&mut response);
                answer_section.encode(&mut response);

                udp_socket
                    .send_to(&response, source)
                    .expect("Failed to send response");
            }
            Err(e) => {
                eprintln!("Error receiving data: {}", e);
                break;
            }
        }
    }
}
