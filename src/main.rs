use std::net::UdpSocket;

use bytes::BytesMut;

#[derive(Default, Debug)]
struct Header {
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
    ancount: u16,
    nscount: u16,
    arcount: u16,
}

struct Question {
    labels: Vec<String>,
    qtype: u16,
    qclass: u16,
}
impl Question {
    pub fn encode(&self, buffer: &mut BytesMut) {
        // encode the length of the domain name
        //

        for label in &self.labels {
            buffer.extend_from_slice(&[label.len() as u8]);
            buffer.extend_from_slice(&label.as_bytes());
        }
        // append a null byte to terminate the domain name
        buffer.extend_from_slice(&[0]);

        // encode the question type and class
        buffer.extend_from_slice(&self.qtype.to_be_bytes());
        buffer.extend_from_slice(&self.qclass.to_be_bytes());
    }
}

impl Header {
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
}

fn main() {
    let udp_socket = UdpSocket::bind("127.0.0.1:2053").expect("Failed to bind to address");
    let mut buf = [0; 512];

    loop {
        match udp_socket.recv_from(&mut buf) {
            Ok((size, source)) => {
                println!("Received {} bytes from {}", size, source);
                let mut response = BytesMut::new();
                let domain_name = "codecrafters.io";

                let question = Question {
                    labels: domain_name
                        .split('.')
                        .map(|label| label.to_string())
                        .collect(),
                    qtype: 1,
                    qclass: 1,
                };

                let mut header = Header::new();
                header.id = 1234;
                header.qr = 1;
                header.qdcount = 1;

                header.encode(&mut response);

                // encode the question
                question.encode(&mut response);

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
