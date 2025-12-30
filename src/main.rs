use std::net::UdpSocket;

use bytes::BytesMut;

struct Header {
    id: u16,    // packet identifier, response packets must reply with the same id (UDP)
    qr: bool,   // query / response -> query (0) or response (1)
    opcode: u8, // operation code -> query (0), inverse query (1), status request (2)
    aa: u8,
    tc: u8,
    rd: u8,
}

fn main() {
    let udp_socket = UdpSocket::bind("127.0.0.1:2053").expect("Failed to bind to address");
    let mut buf = [0; 512];

    loop {
        match udp_socket.recv_from(&mut buf) {
            Ok((size, source)) => {
                println!("Received {} bytes from {}", size, source);
                let mut response = BytesMut::new();
                let identifier: u16 = 1234;
                let qr: u8 = 1;
                let opcode: u8 = 0;
                let aa: u8 = 0;
                let tc: u8 = 0;
                let rd: u8 = 0;
                let ra: u8 = 0;
                let z: u8 = 0;
                let rcode: u8 = 0;
                let qdcount: u16 = 0;
                let ancount: u16 = 0;
                let nscount: u16 = 0;
                let arcount: u16 = 0;
                response.extend_from_slice(&identifier.to_be_bytes());

                // prepare the bit flags (bit packing like it's 1992)

                // This is the spec (of the first byte)
                //    +---+---------------+---+---+---+
                //    |QR |     OPCODE    |AA |TC |RD |
                //    +---+---+---+---+---+---+---+---+
                //    | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
                //    +---+---+---+---+---+---+---+---+

                // bit operations example: QR (1 Bit) = 1:
                //    +---+---+---+---+---+---+---+---+
                //    | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 1 |  qr = 1
                //    +---+---+---+---+---+---+---+---+
                // -> left shift by 7 bits to it's place
                //    +---+---------------+---+---+---+
                //    |QR |     OPCODE    |AA |TC |RD |
                //    +---+---+---+---+---+---+---+---+
                //    | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |  qr = 1
                //    +---+---+---+---+---+---+---+---+

                // bit operations example: OPCODE (4 Bits) = 15:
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
                //  = | 1 | 1 | 1 | 1 | 1 | 0 | 0 | 0 |  = everything where it needs to be
                //    +---+---+---+---+---+---+---+---+

                // first flag byte:
                // qr is only one bit, so we shift it to the left by 7 bits
                // opcode is four bits, so we shift it to the left by 3 bits
                // aa is one bit, so we shift it to the left by 2 bits
                // tc is one bit, so we shift it to the left by 1 bit
                // rd is one bit and we have one bit left, so no need to shift.
                // -> filled the whole first byte (8 bits) with all values!
                let first_flag_byte = (qr << 7) | (opcode << 3) | (aa << 2) | (tc << 1) | rd;

                // second flag byte:
                // ra is one bit, so we shift it to the left by 7 bits
                // z is three bits, so we shift it to the left by 4 bits
                // rcode is four bits, so we shift it to the left by 0 bits
                // -> filled the whole second byte (8 bits) with all values!
                let second_flag_byte = (ra << 7) | (z << 4) | rcode;

                response.extend_from_slice(&[first_flag_byte]);
                response.extend_from_slice(&[second_flag_byte]);

                response.extend_from_slice(&qdcount.to_be_bytes());
                response.extend_from_slice(&ancount.to_be_bytes());
                response.extend_from_slice(&nscount.to_be_bytes());
                response.extend_from_slice(&arcount.to_be_bytes());

                println!("header length: {:?}", response.len());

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
