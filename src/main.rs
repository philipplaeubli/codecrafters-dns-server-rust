use std::net::UdpSocket;

use bytes::BytesMut;

use crate::sections::{AnswerSection, HeaderSection, ResourceRecord, read_question};
mod sections;

fn main() {
    let udp_socket = UdpSocket::bind("127.0.0.1:2053").expect("Failed to bind to address");
    let mut input_buffer = BytesMut::zeroed(512);

    loop {
        match udp_socket.recv_from(&mut input_buffer) {
            Ok((size, source)) => {
                println!("Received {} bytes from {}", size, source);

                let incoming_header_data = HeaderSection::decode(&mut input_buffer);
                let mut questions = Vec::new();
                for _ in 0..incoming_header_data.qdcount {
                    questions.push(read_question(&mut input_buffer));
                }
                println!("parsed {} questions: {:?}", questions.len(), questions);

                let mut output_buffer = BytesMut::new();

                let mut header = HeaderSection::new();
                header.id = incoming_header_data.id;
                header.qr = 1;
                header.opcode = incoming_header_data.opcode;
                header.rd = incoming_header_data.rd;
                header.rcode = incoming_header_data.rcode;
                header.qdcount = incoming_header_data.qdcount;
                header.ancount = 1;

                let answer_section = AnswerSection {
                    records: questions
                        .iter()
                        .map(|question| ResourceRecord {
                            name: question.labels.clone(),
                            rtype: 1,
                            rclass: 1,
                            ttl: 3600,
                            rdata: vec![192, 168, 1, 1],
                            rlength: 4,
                        })
                        .collect(),
                };

                header.encode(&mut output_buffer);

                for question in questions {
                    question.encode(&mut output_buffer);
                }
                answer_section.encode(&mut output_buffer);

                udp_socket
                    .send_to(&output_buffer, source)
                    .expect("Failed to send response");
            }
            Err(e) => {
                eprintln!("Error receiving data: {}", e);
                break;
            }
        }
    }
}
