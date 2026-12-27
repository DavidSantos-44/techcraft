//! Sons externos locais (`soundpack.rs`): descoberta, layouts
//! (árvore `sounds/…`, zip, pasta `assets` da instalação com
//! `indexes/*.json` + `objects/xx/hash`), `sounds.json`,
//! decodificação Vorbis e fallback procedural.
//!
//! Nenhum som de terceiros aqui: o `.ogg` de fixture é um seno de
//! 440 Hz, 0,2 s, mono, 8 kHz, gerado por nós com ffmpeg
//! (`ffmpeg -f lavfi -i "aevalsrc=0.9*sin(2*PI*440*t):s=8000:d=0.2"
//! -ac 1 -c:a libvorbis -q:a -2`) em 2026-12-12 e embutido como
//! bytes abaixo só para o teste decodificar um Vorbis de verdade.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use jogo_voxel::audio::{AudioEngine, Material, MobVoice, Sound};
use jogo_voxel::soundpack::{
    candidate_paths, decode_ogg, load_first, load_from_path,
};

const RATE: u32 = 44_100;

/// Seno de 440 Hz gerado por nós (ver topo do arquivo).
const FIXTURE_OGG: &[u8] = &[
    79, 103, 103, 83, 0, 2, 0, 0, 0, 0, 0, 0, 0, 0, 200, 54, 174, 199, 0, 0,
    0, 0, 193, 48, 99, 225, 1, 30, 1, 118, 111, 114, 98, 105, 115, 0, 0, 0, 0, 1,
    64, 31, 0, 0, 0, 0, 0, 0, 128, 87, 0, 0, 0, 0, 0, 0, 153, 1, 79, 103,
    103, 83, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 200, 54, 174, 199, 1, 0, 0, 0,
    3, 16, 195, 89, 11, 64, 255, 255, 255, 255, 255, 255, 255, 255, 255, 181, 3, 118, 111, 114,
    98, 105, 115, 13, 0, 0, 0, 76, 97, 118, 102, 54, 50, 46, 49, 50, 46, 49, 48, 50,
    1, 0, 0, 0, 31, 0, 0, 0, 101, 110, 99, 111, 100, 101, 114, 61, 76, 97, 118, 99,
    54, 50, 46, 50, 56, 46, 49, 48, 50, 32, 108, 105, 98, 118, 111, 114, 98, 105, 115, 1,
    5, 118, 111, 114, 98, 105, 115, 18, 66, 67, 86, 1, 0, 0, 1, 0, 12, 82, 20, 33,
    37, 25, 83, 74, 99, 8, 149, 82, 82, 41, 5, 29, 99, 80, 91, 71, 29, 99, 212, 57,
    70, 33, 100, 16, 83, 136, 73, 25, 165, 123, 79, 42, 149, 88, 74, 200, 17, 82, 88, 41,
    69, 29, 83, 76, 83, 73, 149, 82, 150, 41, 69, 29, 99, 20, 83, 72, 33, 83, 214, 49,
    101, 161, 115, 20, 75, 134, 73, 9, 37, 108, 77, 174, 116, 22, 75, 232, 153, 99, 150, 49,
    70, 29, 99, 206, 90, 74, 157, 99, 214, 49, 69, 29, 99, 82, 82, 73, 161, 115, 24, 58,
    102, 37, 100, 20, 58, 70, 197, 232, 98, 124, 48, 58, 149, 162, 66, 40, 190, 199, 222, 82,
    233, 45, 133, 138, 91, 138, 189, 215, 26, 83, 235, 45, 132, 24, 75, 105, 193, 8, 97, 115,
    237, 181, 213, 220, 74, 106, 197, 24, 99, 140, 49, 198, 197, 226, 83, 40, 130, 208, 144, 85,
    0, 0, 1, 0, 0, 64, 4, 1, 66, 67, 86, 1, 0, 10, 0, 0, 194, 80, 12, 69,
    81, 128, 208, 144, 85, 0, 64, 6, 0, 128, 0, 20, 69, 113, 20, 199, 113, 28, 71, 146,
    36, 203, 2, 66, 67, 86, 1, 0, 64, 0, 0, 2, 0, 0, 40, 142, 225, 40, 146, 35,
    73, 146, 100, 89, 150, 101, 89, 150, 166, 121, 150, 168, 185, 170, 47, 251, 174, 46, 235, 174,
    237, 234, 186, 14, 132, 134, 172, 4, 0, 200, 0, 0, 24, 134, 33, 135, 222, 73, 204, 144,
    83, 144, 73, 38, 41, 85, 204, 57, 8, 161, 245, 14, 57, 229, 20, 100, 210, 82, 198, 152,
    98, 140, 81, 206, 144, 83, 12, 49, 5, 49, 134, 208, 41, 133, 16, 212, 78, 57, 165, 12,
    34, 8, 67, 72, 157, 100, 206, 32, 75, 61, 232, 224, 98, 231, 56, 16, 26, 178, 34, 0,
    136, 2, 0, 0, 140, 65, 140, 33, 198, 144, 115, 12, 74, 6, 33, 114, 142, 73, 200, 32,
    68, 206, 57, 41, 157, 148, 76, 74, 40, 173, 180, 150, 73, 9, 45, 149, 214, 34, 231, 156,
    148, 78, 74, 38, 165, 180, 22, 82, 203, 164, 148, 214, 66, 43, 5, 0, 0, 4, 56, 0,
    0, 4, 88, 8, 133, 134, 172, 8, 0, 162, 0, 0, 16, 131, 144, 82, 72, 41, 196, 148,
    98, 78, 49, 135, 148, 82, 142, 41, 199, 144, 82, 204, 57, 197, 152, 114, 140, 49, 232, 32,
    84, 204, 49, 200, 28, 132, 72, 41, 197, 24, 115, 78, 57, 230, 32, 100, 12, 42, 230, 28,
    132, 12, 50, 1, 0, 0, 1, 14, 0, 0, 1, 22, 66, 161, 33, 43, 2, 128, 56, 1,
    0, 131, 36, 105, 154, 165, 105, 162, 104, 105, 154, 40, 122, 166, 168, 170, 162, 40, 170, 170,
    229, 121, 166, 233, 153, 166, 170, 122, 162, 169, 170, 166, 170, 186, 174, 169, 170, 174, 108, 121,
    158, 105, 122, 166, 168, 170, 158, 41, 170, 170, 169, 170, 174, 107, 170, 170, 235, 138, 170, 106,
    203, 166, 171, 218, 182, 233, 170, 182, 236, 202, 178, 110, 187, 178, 172, 219, 158, 170, 202, 182,
    169, 186, 178, 110, 170, 174, 109, 187, 178, 108, 235, 174, 44, 219, 186, 228, 121, 170, 234, 153,
    166, 235, 122, 166, 233, 186, 170, 235, 218, 178, 234, 186, 178, 237, 153, 166, 235, 138, 170, 43,
    219, 166, 235, 202, 178, 235, 202, 182, 173, 202, 178, 174, 107, 166, 233, 186, 162, 171, 218, 174,
    169, 186, 178, 237, 202, 174, 109, 187, 178, 172, 251, 166, 235, 234, 182, 234, 202, 186, 174, 202,
    178, 238, 219, 182, 174, 251, 178, 173, 11, 187, 232, 186, 182, 174, 202, 174, 174, 171, 178, 172,
    235, 178, 45, 235, 182, 108, 219, 66, 201, 243, 84, 213, 51, 77, 215, 245, 76, 211, 117, 85,
    215, 181, 109, 213, 117, 109, 91, 51, 77, 215, 53, 93, 87, 150, 69, 213, 117, 101, 213, 149,
    117, 93, 117, 101, 91, 247, 76, 211, 117, 77, 87, 149, 101, 211, 85, 101, 89, 149, 101, 221,
    118, 101, 87, 151, 69, 215, 181, 109, 85, 150, 125, 93, 117, 101, 95, 151, 109, 221, 247, 101,
    89, 215, 125, 211, 117, 117, 91, 149, 101, 219, 87, 101, 89, 247, 101, 93, 247, 133, 89, 183,
    125, 221, 83, 85, 91, 55, 93, 87, 215, 77, 215, 213, 125, 91, 215, 125, 97, 182, 109, 223,
    23, 93, 87, 215, 85, 217, 214, 133, 85, 150, 117, 223, 214, 125, 101, 152, 117, 157, 48, 186,
    174, 174, 171, 182, 236, 235, 170, 44, 235, 190, 174, 235, 198, 48, 235, 186, 48, 172, 186, 109,
    252, 174, 173, 11, 195, 171, 235, 198, 177, 235, 190, 174, 220, 190, 143, 106, 219, 190, 240, 234,
    182, 49, 188, 186, 110, 28, 187, 176, 27, 191, 237, 251, 198, 177, 169, 170, 109, 155, 174, 171,
    235, 166, 43, 235, 186, 108, 235, 190, 111, 235, 186, 113, 140, 174, 171, 235, 170, 44, 251, 186,
    234, 202, 190, 111, 235, 186, 240, 235, 190, 47, 12, 163, 235, 234, 186, 42, 203, 186, 176, 218,
    178, 175, 203, 186, 46, 12, 187, 174, 27, 195, 106, 219, 194, 238, 218, 186, 112, 204, 178, 46,
    12, 183, 239, 43, 199, 175, 11, 67, 213, 182, 133, 225, 213, 117, 163, 171, 219, 198, 111, 11,
    195, 210, 55, 118, 190, 0, 0, 128, 1, 7, 0, 128, 0, 19, 202, 64, 161, 33, 43, 2,
    128, 56, 1, 0, 6, 33, 8, 21, 99, 16, 42, 198, 32, 132, 16, 82, 10, 33, 164, 84,
    49, 6, 33, 99, 14, 74, 198, 28, 148, 16, 74, 73, 33, 148, 210, 42, 198, 32, 100, 142,
    73, 200, 28, 147, 16, 74, 104, 169, 148, 208, 74, 40, 165, 165, 80, 74, 75, 161, 148, 214,
    82, 106, 45, 166, 212, 90, 12, 161, 180, 20, 74, 105, 173, 148, 210, 90, 106, 41, 182, 212,
    82, 108, 21, 99, 16, 50, 231, 164, 100, 142, 73, 40, 165, 180, 86, 74, 105, 41, 115, 76,
    74, 198, 160, 164, 14, 66, 42, 165, 164, 210, 74, 73, 173, 101, 206, 73, 201, 160, 163, 210,
    57, 72, 169, 164, 210, 82, 73, 169, 181, 80, 74, 107, 161, 148, 214, 74, 74, 177, 165, 210,
    74, 109, 173, 197, 26, 74, 105, 45, 164, 210, 90, 73, 169, 181, 212, 82, 109, 173, 181, 90,
    35, 198, 32, 100, 140, 65, 201, 156, 147, 82, 74, 73, 169, 148, 210, 90, 230, 156, 148, 14,
    58, 42, 153, 131, 146, 74, 41, 169, 149, 146, 82, 172, 152, 147, 210, 65, 40, 37, 131, 140,
    74, 73, 165, 181, 146, 74, 43, 161, 148, 214, 74, 74, 177, 133, 82, 90, 107, 173, 213, 152,
    82, 75, 53, 148, 146, 90, 73, 169, 197, 80, 74, 107, 173, 181, 26, 83, 43, 53, 133, 80,
    82, 11, 165, 180, 22, 74, 105, 173, 181, 86, 107, 106, 45, 182, 80, 66, 107, 161, 164, 22,
    75, 42, 49, 181, 22, 99, 109, 173, 197, 24, 74, 105, 173, 164, 18, 91, 41, 169, 197, 22,
    91, 141, 173, 181, 88, 83, 75, 53, 150, 146, 98, 108, 173, 213, 216, 74, 45, 57, 214, 90,
    107, 74, 45, 214, 210, 82, 140, 173, 181, 152, 91, 76, 185, 197, 88, 107, 13, 37, 180, 22,
    74, 105, 173, 148, 210, 90, 74, 173, 197, 214, 90, 173, 161, 148, 214, 74, 42, 177, 149, 146,
    90, 108, 173, 213, 216, 90, 140, 53, 148, 210, 98, 41, 41, 181, 144, 74, 108, 173, 181, 88,
    91, 108, 53, 166, 150, 98, 108, 177, 213, 88, 82, 139, 49, 198, 88, 115, 75, 181, 213, 148,
    90, 139, 173, 181, 88, 75, 43, 53, 198, 24, 107, 110, 53, 229, 82, 0, 0, 192, 128, 3,
    0, 64, 128, 9, 101, 160, 208, 144, 149, 0, 64, 20, 0, 0, 96, 12, 99, 140, 65, 104,
    20, 114, 204, 57, 41, 141, 82, 206, 57, 39, 37, 115, 14, 66, 8, 41, 101, 206, 65, 8,
    33, 165, 206, 57, 8, 165, 180, 212, 57, 7, 161, 148, 148, 66, 41, 41, 165, 20, 91, 40,
    37, 165, 214, 90, 44, 0, 0, 160, 192, 1, 0, 32, 192, 6, 77, 137, 197, 1, 10, 13,
    89, 9, 0, 68, 1, 0, 32, 198, 40, 197, 24, 132, 198, 32, 165, 24, 131, 208, 24, 163,
    20, 99, 16, 42, 165, 24, 115, 14, 66, 165, 20, 99, 206, 65, 200, 24, 115, 206, 65, 41,
    25, 99, 206, 65, 39, 37, 132, 16, 66, 41, 165, 132, 16, 66, 40, 165, 148, 2, 0, 0,
    10, 28, 0, 0, 2, 108, 208, 148, 88, 28, 160, 208, 144, 21, 1, 64, 20, 0, 0, 96,
    12, 98, 12, 49, 134, 32, 116, 82, 58, 41, 17, 132, 76, 74, 39, 165, 145, 18, 90, 11,
    41, 101, 150, 74, 138, 37, 198, 204, 90, 137, 173, 196, 216, 72, 9, 173, 133, 214, 50, 107,
    37, 198, 210, 98, 70, 173, 196, 88, 98, 42, 0, 0, 236, 192, 1, 0, 236, 192, 66, 40,
    52, 100, 37, 0, 144, 7, 0, 64, 24, 163, 20, 99, 206, 57, 103, 16, 98, 204, 57, 8,
    33, 52, 8, 49, 230, 28, 132, 16, 42, 198, 156, 115, 14, 66, 8, 21, 99, 206, 57, 7,
    33, 132, 206, 57, 231, 32, 132, 16, 66, 231, 156, 115, 16, 66, 8, 161, 131, 16, 66, 8,
    165, 148, 210, 65, 8, 33, 132, 82, 74, 233, 32, 132, 16, 66, 41, 165, 116, 16, 66, 8,
    161, 148, 82, 10, 0, 0, 42, 112, 0, 0, 8, 176, 81, 100, 115, 130, 145, 160, 66, 67,
    86, 2, 0, 121, 0, 0, 128, 49, 74, 57, 39, 37, 165, 70, 41, 198, 32, 164, 20, 91,
    163, 20, 99, 16, 82, 106, 173, 98, 12, 66, 74, 173, 197, 88, 49, 6, 33, 165, 214, 98,
    236, 32, 164, 212, 90, 140, 181, 118, 16, 82, 106, 45, 198, 90, 67, 74, 173, 197, 88, 107,
    206, 33, 165, 214, 98, 172, 53, 215, 212, 90, 140, 181, 230, 220, 123, 106, 45, 198, 90, 115,
    206, 185, 0, 0, 220, 5, 7, 0, 176, 3, 27, 69, 54, 39, 24, 9, 42, 52, 100, 37,
    0, 144, 7, 0, 64, 32, 164, 20, 99, 140, 57, 135, 148, 98, 140, 49, 231, 156, 67, 74,
    49, 198, 152, 115, 206, 41, 198, 24, 115, 206, 57, 231, 20, 99, 140, 57, 231, 156, 115, 140,
    49, 231, 156, 115, 206, 57, 198, 152, 115, 206, 57, 231, 156, 115, 206, 57, 231, 160, 131, 144,
    57, 231, 156, 115, 208, 65, 232, 156, 115, 206, 57, 8, 33, 116, 206, 57, 231, 28, 132, 16,
    10, 0, 0, 42, 112, 0, 0, 8, 176, 81, 100, 115, 130, 145, 160, 66, 67, 86, 2, 0,
    225, 0, 0, 128, 49, 148, 82, 74, 41, 165, 148, 82, 74, 168, 163, 148, 82, 74, 41, 165,
    148, 82, 2, 33, 165, 148, 82, 74, 41, 165, 148, 82, 74, 41, 165, 148, 82, 74, 41, 165,
    148, 82, 74, 41, 165, 148, 82, 74, 41, 165, 148, 82, 74, 41, 165, 148, 82, 74, 41, 165,
    148, 82, 74, 41, 165, 148, 82, 74, 41, 165, 148, 82, 74, 41, 165, 148, 82, 74, 41, 165,
    148, 82, 74, 41, 165, 148, 82, 74, 41, 165, 148, 82, 74, 41, 165, 148, 82, 74, 41, 165,
    148, 82, 74, 41, 165, 148, 82, 74, 41, 165, 148, 82, 74, 41, 165, 148, 82, 74, 41, 165,
    148, 82, 74, 41, 165, 148, 82, 74, 41, 149, 82, 74, 41, 165, 148, 82, 74, 41, 165, 148,
    82, 74, 41, 165, 0, 32, 223, 10, 7, 0, 255, 7, 27, 103, 88, 73, 58, 43, 28, 13,
    46, 52, 100, 37, 0, 16, 14, 0, 0, 24, 195, 24, 132, 140, 57, 39, 37, 165, 134, 49,
    8, 165, 116, 78, 74, 73, 37, 53, 140, 65, 40, 165, 115, 18, 82, 74, 41, 131, 208, 90,
    106, 165, 164, 210, 82, 74, 25, 132, 148, 98, 11, 33, 149, 148, 90, 10, 165, 180, 86, 107,
    41, 169, 181, 148, 82, 40, 41, 197, 26, 75, 74, 169, 165, 214, 50, 231, 36, 164, 146, 90,
    75, 173, 182, 152, 57, 7, 165, 164, 214, 90, 106, 173, 197, 16, 66, 74, 177, 181, 214, 82,
    107, 177, 117, 82, 82, 73, 173, 181, 214, 90, 109, 45, 164, 148, 90, 107, 45, 198, 214, 98,
    108, 37, 165, 150, 90, 107, 169, 197, 214, 90, 76, 169, 181, 22, 91, 75, 45, 198, 214, 98,
    75, 173, 197, 216, 98, 139, 49, 198, 26, 11, 0, 224, 110, 112, 0, 128, 72, 176, 113, 134,
    149, 164, 179, 194, 209, 224, 66, 67, 86, 2, 0, 33, 1, 0, 4, 50, 74, 57, 231, 156,
    131, 16, 66, 8, 33, 82, 138, 49, 231, 160, 131, 16, 66, 8, 33, 68, 74, 49, 230, 156,
    131, 16, 66, 8, 33, 132, 140, 49, 231, 32, 132, 16, 66, 8, 161, 148, 144, 49, 230, 28,
    132, 16, 66, 8, 33, 132, 82, 58, 231, 32, 132, 80, 74, 9, 165, 148, 82, 74, 231, 28,
    132, 16, 66, 8, 165, 148, 82, 74, 9, 33, 132, 16, 66, 40, 165, 148, 82, 74, 41, 33,
    132, 16, 74, 41, 165, 148, 82, 74, 41, 37, 132, 16, 66, 40, 165, 148, 82, 74, 41, 165,
    132, 16, 66, 40, 165, 148, 82, 74, 41, 165, 148, 16, 66, 40, 165, 148, 82, 74, 41, 165,
    148, 18, 66, 8, 161, 148, 82, 74, 41, 165, 148, 82, 66, 8, 165, 148, 82, 74, 41, 165,
    148, 82, 74, 40, 33, 132, 82, 74, 41, 165, 148, 82, 74, 9, 37, 148, 82, 74, 41, 165,
    148, 82, 74, 41, 33, 148, 82, 74, 41, 165, 148, 82, 74, 41, 165, 0, 0, 128, 3, 7,
    0, 128, 0, 35, 232, 36, 163, 202, 34, 108, 52, 225, 194, 3, 16, 0, 0, 0, 2, 0,
    2, 76, 0, 129, 1, 130, 130, 81, 8, 2, 132, 17, 8, 0, 0, 0, 0, 0, 8, 0,
    248, 0, 0, 72, 10, 128, 136, 136, 104, 230, 12, 14, 16, 18, 20, 22, 24, 26, 28, 30,
    32, 34, 36, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 4, 79, 103, 103, 83,
    0, 4, 64, 6, 0, 0, 0, 0, 0, 0, 200, 54, 174, 199, 2, 0, 0, 0, 67, 78,
    41, 61, 8, 23, 19, 19, 19, 19, 19, 22, 47, 170, 156, 153, 121, 229, 21, 0, 252, 98,
    50, 0, 0, 16, 82, 36, 188, 82, 238, 78, 175, 250, 61, 2, 178, 158, 153, 221, 141, 87,
    0, 240, 84, 1, 0, 0, 0, 4, 66, 46, 53, 198, 20, 178, 158, 153, 221, 141, 87, 0,
    160, 42, 0, 0, 0, 64, 72, 33, 149, 129, 86, 3, 178, 158, 153, 221, 141, 87, 0, 240,
    89, 5, 0, 0, 0, 0, 228, 246, 233, 76, 1, 178, 158, 153, 221, 141, 87, 0, 232, 223,
    83, 0, 0, 0, 0, 54, 124, 108, 189, 18, 178, 158, 153, 221, 141, 87, 0, 232, 127, 47,
    0, 0, 0, 176, 193, 134, 147, 221, 6, 174, 157, 153, 89, 225, 21, 0, 250, 247, 9, 0,
    0, 96, 138, 166, 83, 12, 203, 231, 131, 3, 21, 146, 207, 147, 224, 206, 215, 43, 0, 244,
    31, 221, 109, 2, 149, 10, 0, 78, 240, 91, 215, 151, 57, 253, 227, 195, 101, 168, 136, 138,
    168, 136, 138, 168, 136, 138, 72, 34, 137, 36, 18, 75, 89, 202, 210, 45, 221, 82,
];

struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> Self {
        static COUNTER: AtomicUsize = AtomicUsize::new(0);
        let n = COUNTER.fetch_add(1, Ordering::SeqCst);
        let path = std::env::temp_dir()
            .join(format!("techcraft-sons-{tag}-{}-{n}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).unwrap();
        Self(path)
    }

    fn write(&self, rel: &str, bytes: &[u8]) -> PathBuf {
        let path = self.0.join(rel);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, bytes).unwrap();
        path
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Zip mínimo (entradas stored) para testar o leitor sem crate.
fn make_zip(entries: &[(&str, &[u8])]) -> Vec<u8> {
    let mut out: Vec<u8> = Vec::new();
    let mut central: Vec<u8> = Vec::new();
    for (name, data) in entries {
        let crc = jogo_voxel::texpack::crc32(data);
        let local_offset = out.len() as u32;
        out.extend_from_slice(&0x0403_4b50u32.to_le_bytes());
        out.extend_from_slice(&20u16.to_le_bytes()); // versão
        out.extend_from_slice(&0u16.to_le_bytes()); // flags
        out.extend_from_slice(&0u16.to_le_bytes()); // método stored
        out.extend_from_slice(&0u16.to_le_bytes()); // hora
        out.extend_from_slice(&0u16.to_le_bytes()); // data
        out.extend_from_slice(&crc.to_le_bytes());
        out.extend_from_slice(&(data.len() as u32).to_le_bytes());
        out.extend_from_slice(&(data.len() as u32).to_le_bytes());
        out.extend_from_slice(&(name.len() as u16).to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes()); // extra
        out.extend_from_slice(name.as_bytes());
        out.extend_from_slice(data);

        central.extend_from_slice(&0x0201_4b50u32.to_le_bytes());
        central.extend_from_slice(&20u16.to_le_bytes()); // versão que fez
        central.extend_from_slice(&20u16.to_le_bytes()); // versão mínima
        central.extend_from_slice(&0u16.to_le_bytes()); // flags
        central.extend_from_slice(&0u16.to_le_bytes()); // método
        central.extend_from_slice(&0u16.to_le_bytes()); // hora
        central.extend_from_slice(&0u16.to_le_bytes()); // data
        central.extend_from_slice(&crc.to_le_bytes());
        central.extend_from_slice(&(data.len() as u32).to_le_bytes());
        central.extend_from_slice(&(data.len() as u32).to_le_bytes());
        central.extend_from_slice(&(name.len() as u16).to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes()); // extra
        central.extend_from_slice(&0u16.to_le_bytes()); // comentário
        central.extend_from_slice(&0u16.to_le_bytes()); // disco
        central.extend_from_slice(&0u16.to_le_bytes()); // attrs internos
        central.extend_from_slice(&0u32.to_le_bytes()); // attrs externos
        central.extend_from_slice(&local_offset.to_le_bytes());
        central.extend_from_slice(name.as_bytes());
    }
    let central_offset = out.len() as u32;
    out.extend_from_slice(&central);
    out.extend_from_slice(&0x0605_4b50u32.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes()); // disco
    out.extend_from_slice(&0u16.to_le_bytes()); // disco do central
    out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
    out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
    out.extend_from_slice(&(central.len() as u32).to_le_bytes());
    out.extend_from_slice(&central_offset.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes()); // comentário
    out
}

#[test]
fn decodifica_ogg_de_verdade_e_reamostra() {
    let samples = decode_ogg(FIXTURE_OGG, RATE).expect("fixture decodifica");
    // 0,2 s a 44,1 kHz ≈ 8820 amostras (tolerância do Vorbis).
    assert!(
        (7_500..=10_000).contains(&samples.len()),
        "duracao inesperada: {} amostras",
        samples.len()
    );
    let peak = samples.iter().fold(0.0f32, |m, s| m.max(s.abs()));
    let rms = (samples.iter().map(|s| s * s).sum::<f32>() / samples.len() as f32).sqrt();
    assert!(peak > 0.3 && peak <= 1.0, "pico {peak}");
    assert!(rms > 0.2, "rms {rms} (seno nao pode ser silencio)");
    assert!(samples.iter().all(|s| s.is_finite()));
    // Lixo não decodifica: erro, não panic.
    assert!(decode_ogg(b"isto nao e ogg", RATE).is_err());
    assert!(decode_ogg(&[], RATE).is_err());
}

// The catalog grew by twelve species after the initial 102-event
// baseline, plus two trader/llama events in QA aldeia and four composter
// events in its private profile. Explicit fixtures verify their mappings.
fn later_sound_events()->Vec<(Sound,&'static str)>{
    use jogo_voxel::audio::MobVoice as V;
    let mut extra=vec![
        (Sound::MobAmbient(V::Piglin),"entity.piglin.ambient"),
        (Sound::MobAmbient(V::PiglinBrute),"entity.piglin_brute.ambient"),
        (Sound::MobAmbient(V::Allay),"entity.allay.ambient"),
        (Sound::MobAmbient(V::Axolotl),"entity.axolotl.idle"),
        (Sound::MobAmbient(V::Goat),"entity.goat.ambient"),
        (Sound::MobAmbient(V::Fox),"entity.fox.ambient"),
        (Sound::MobAmbient(V::PolarBear),"entity.polar_bear.ambient"),
        (Sound::MobAmbient(V::Panda),"entity.panda.ambient"),
        (Sound::MobAmbient(V::Hoglin),"entity.hoglin.ambient"),
        (Sound::MobAmbient(V::Zoglin),"entity.zoglin.ambient"),
        (Sound::MobAmbient(V::Strider),"entity.strider.ambient"),
        (Sound::MobAmbient(V::Ravager),"entity.ravager.ambient"),
    ];
    #[cfg(feature="qa-aldeia")]
    extra.extend([(Sound::WanderingTraderYes,"entity.wandering_trader.yes"),(Sound::LlamaSpit,"entity.llama.spit")]);
    #[cfg(any(feature="qa-composter-feedback",feature="qa-composter-common-app"))]
    extra.extend([(Sound::ComposterFill,"block.composter.fill"),(Sound::ComposterFillSuccess,"block.composter.fill_success"),(Sound::ComposterReady,"block.composter.ready"),(Sound::ComposterEmpty,"block.composter.empty")]);
    extra
}
#[test]
fn layout_pasta_sounds_variantes_e_cobertura() {
    let dir = TempDir::new("pasta");
    dir.write("sons/sounds/dig/stone1.ogg", FIXTURE_OGG);
    dir.write("sons/sounds/dig/stone2.ogg", FIXTURE_OGG);
    dir.write("sons/sounds/step/grass1.ogg", FIXTURE_OGG);
    dir.write("sons/sounds/random/click.ogg", FIXTURE_OGG);
    let mut pack = load_from_path(&dir.path().join("sons"), RATE).unwrap();
    assert_eq!(pack.files_indexed(), 4);
    // Cobertura com os troncos alternativos: dig/stone cobre
    // quebrar/colocar pedra, vidro e metal (6); step/grass cobre
    // bater/pisar terra, folhas e arbusto (6); mais o clique legado
    // random/click = 13 dos eventos totais, sem contar chuva.
    assert_eq!(pack.events_total(), 102+jogo_voxel::note_block::Instrument::ALL.len()+later_sound_events().len());
    assert_eq!(pack.events_covered(), 13);
    for i in jogo_voxel::note_block::Instrument::ALL { assert!(pack.chosen_file(Sound::NoteBlock(i,12),0).is_none()); }
    assert!(!pack.has_rain());

    // Variante numerada sorteada pelo seed: as duas aparecem.
    let mut chosen: Vec<String> = (0..8)
        .map(|seed| {
            pack.chosen_file(Sound::BlockBreak(Material::Stone), seed)
                .unwrap()
        })
        .collect();
    chosen.sort();
    chosen.dedup();
    assert_eq!(
        chosen,
        vec![
            "sounds/dig/stone1.ogg".to_string(),
            "sounds/dig/stone2.ogg".to_string()
        ]
    );
    assert_eq!(
        pack.chosen_file(Sound::UiClick, 0).as_deref(),
        Some("sounds/random/click.ogg")
    );

    // Amostras prontas com variação de pitch entre toques.
    let lengths: Vec<usize> = (0..6)
        .map(|seed| {
            pack.samples_for(Sound::BlockBreak(Material::Stone), seed)
                .expect("pedra externa")
                .0
                .len()
        })
        .collect();
    assert!(lengths.iter().all(|len| *len > 5_000));
    assert!(
        lengths.iter().any(|len| *len != lengths[0]),
        "pitch nao variou: {lengths:?}"
    );

    // Sem arquivo no pacote = fallback procedural (None aqui).
    assert!(pack.samples_for(Sound::Explosion, 0).is_none());
    assert!(pack.chosen_file(Sound::Thunder, 0).is_none());
    // Ambiente/máquina nunca vêm do pacote.
    assert!(pack.samples_for(Sound::AmbientDay, 0).is_none());
    assert!(pack.samples_for(Sound::AmbientNight, 0).is_none());
    assert!(pack.samples_for(Sound::MachineHum, 0).is_none());
}

#[test]
fn layouts_minecraft_e_arvore_solta() {
    // assets/minecraft/sounds/… e minecraft/sounds/…
    let dir = TempDir::new("layouts");
    dir.write("a/assets/minecraft/sounds/dig/wood1.ogg", FIXTURE_OGG);
    dir.write("b/minecraft/sounds/step/sand1.ogg", FIXTURE_OGG);
    // Árvore solta: a pasta apontada já é a sounds/.
    dir.write("c/dig/glass1.ogg", FIXTURE_OGG);
    // Pasta extra por cima.
    dir.write("d/MeuPack/sounds/random/orb.ogg", FIXTURE_OGG);

    let pack = load_from_path(&dir.path().join("a"), RATE).unwrap();
    assert_eq!(
        pack.chosen_file(Sound::BlockBreak(Material::Wood), 0).as_deref(),
        Some("sounds/dig/wood1.ogg")
    );
    let pack = load_from_path(&dir.path().join("b"), RATE).unwrap();
    assert_eq!(
        pack.chosen_file(Sound::Step(Material::Sand), 0).as_deref(),
        Some("sounds/step/sand1.ogg")
    );
    let pack = load_from_path(&dir.path().join("c"), RATE).unwrap();
    assert_eq!(
        pack.chosen_file(Sound::BlockBreak(Material::Glass), 0).as_deref(),
        Some("sounds/dig/glass1.ogg")
    );
    let pack = load_from_path(&dir.path().join("d"), RATE).unwrap();
    assert_eq!(
        pack.chosen_file(Sound::Xp, 0).as_deref(),
        Some("sounds/random/orb.ogg")
    );
}

#[test]
fn layout_zip_com_pasta_extra() {
    let dir = TempDir::new("zip");
    let zip = make_zip(&[
        ("MeuPack/assets/minecraft/sounds/dig/wood1.ogg", FIXTURE_OGG),
        ("MeuPack/assets/minecraft/sounds/random/click.ogg", FIXTURE_OGG),
        ("MeuPack/pack.mcmeta", b"{}"),
    ]);
    let path = dir.write("sons-minecraft.zip", &zip);
    let mut pack = load_from_path(&path, RATE).unwrap();
    assert_eq!(pack.files_indexed(), 2);
    let (samples, gain) = pack.samples_for(Sound::UiClick, 3).expect("clique do zip");
    assert!(samples.len() > 5_000);
    assert!(gain > 0.5 && gain <= 1.0, "ganho {gain}");
}

#[test]
fn assets_da_instalacao_resolve_pelo_indice() {
    let dir = TempDir::new("assets");
    // Hashes falsos (hex) com o fixture dentro de objects/xx/hash.
    let hash_stone = "aa".repeat(20);
    let hash_click = "bb".repeat(20);
    let hash_rain = "cc".repeat(20);
    dir.write(&format!("assets/objects/aa/{hash_stone}"), FIXTURE_OGG);
    dir.write(&format!("assets/objects/bb/{hash_click}"), FIXTURE_OGG);
    dir.write(&format!("assets/objects/cc/{hash_rain}"), FIXTURE_OGG);
    // Textura ao lado, na mesma pasta assets: coexistência.
    dir.write("assets/minecraft/textures/block/stone.png", b"png falso");
    // Índice mais novo quebrado e um antigo sem os objetos: o
    // carregador tem que cair para o índice válido (26).
    dir.write("assets/indexes/27.json", b"{quebrado");
    dir.write(
        "assets/indexes/5.json",
        br#"{"objects":{"minecraft/sounds/dig/stone1.ogg":{"hash":"dddddddddddddddddddddddddddddddddddddddd","size":1}}}"#,
    );
    let index = format!(
        r#"{{"objects":{{
            "minecraft/sounds/dig/stone1.ogg":{{"hash":"{hash_stone}","size":1}},
            "minecraft/sounds/random/click.ogg":{{"hash":"{hash_click}","size":1}},
            "minecraft/sounds/ambient/weather/rain1.ogg":{{"hash":"{hash_rain}","size":1}},
            "minecraft/textures/block/stone.png":{{"hash":"{hash_stone}","size":1}},
            "minecraft/lang/pt_br.json":{{"hash":"{hash_click}","size":1}}
        }}}}"#
    );
    dir.write("assets/indexes/26.json", index.as_bytes());

    let mut pack = load_from_path(&dir.path().join("assets"), RATE).unwrap();
    assert_eq!(pack.files_indexed(), 3, "so os sons do indice");
    assert!(pack.source().contains("26.json"), "fonte: {}", pack.source());
    assert_eq!(
        pack.chosen_file(Sound::BlockBreak(Material::Stone), 0).as_deref(),
        Some("sounds/dig/stone1.ogg")
    );
    assert!(pack.has_rain());
    let rain = pack.rain_samples(0).expect("chuva externa");
    assert!(!rain.is_empty());
    // Loop com crossfade: mais curto que o arquivo decodificado.
    let raw = decode_ogg(FIXTURE_OGG, RATE).unwrap();
    assert!(rain.len() < raw.len());
}

#[test]
fn zip_da_pasta_assets_tambem_resolve() {
    let dir = TempDir::new("zip-assets");
    let hash = "ab".repeat(20);
    let index = format!(
        r#"{{"objects":{{"minecraft/sounds/random/levelup.ogg":{{"hash":"{hash}","size":1}}}}}}"#
    );
    let zip = make_zip(&[
        ("assets/indexes/26.json", index.as_bytes()),
        (&format!("assets/objects/ab/{hash}"), FIXTURE_OGG),
    ]);
    let path = dir.write("assets.zip", &zip);
    let pack = load_from_path(&path, RATE).unwrap();
    assert_eq!(
        pack.chosen_file(Sound::LevelUp, 0).as_deref(),
        Some("sounds/random/levelup.ogg")
    );
}

#[test]
fn sounds_json_manda_no_mapeamento() {
    let dir = TempDir::new("sounds-json");
    dir.write("pack/assets/minecraft/sounds/custom/meu_clique.ogg", FIXTURE_OGG);
    dir.write("pack/assets/minecraft/sounds/random/click.ogg", FIXTURE_OGG);
    dir.write(
        "pack/assets/minecraft/sounds.json",
        br#"{
            "ui.button.click": {"sounds": [{"name": "meu.evento", "type": "event"}]},
            "meu.evento": {"sounds": [
                {"name": "custom/meu_clique", "volume": 0.5, "pitch": 1.2}
            ]}
        }"#,
    );
    let mut pack = load_from_path(&dir.path().join("pack"), RATE).unwrap();
    // sounds.json (com referência a evento) ganha do tronco fixo.
    assert_eq!(
        pack.chosen_file(Sound::UiClick, 0).as_deref(),
        Some("sounds/custom/meu_clique.ogg")
    );
    let (_, gain) = pack.samples_for(Sound::UiClick, 0).unwrap();
    assert!(gain > 0.4 && gain < 0.55, "volume do sounds.json: {gain}");
}

#[test]
fn arquivo_quebrado_vira_fallback_sem_panic() {
    let dir = TempDir::new("quebrado");
    dir.write("sons/sounds/dig/stone1.ogg", b"lixo, nao e ogg");
    dir.write("sons/sounds/random/click.ogg", FIXTURE_OGG);
    let mut pack = load_from_path(&dir.path().join("sons"), RATE).unwrap();
    // Indexado, mas não decodifica: None (procedural), nas duas
    // tentativas (falha cacheada, sem repetir aviso).
    assert!(pack.chosen_file(Sound::BlockBreak(Material::Stone), 0).is_some());
    assert!(pack.samples_for(Sound::BlockBreak(Material::Stone), 0).is_none());
    assert!(pack.samples_for(Sound::BlockBreak(Material::Stone), 1).is_none());
    // O resto do pacote continua valendo.
    assert!(pack.samples_for(Sound::UiClick, 0).is_some());
}

#[test]
fn descoberta_env_off_e_ordem_dos_nomes() {
    let dir = TempDir::new("descoberta");
    dir.write("sons-minecraft.zip", b"zip falso");
    std::fs::create_dir_all(dir.path().join("assets")).unwrap();
    let dirs = vec![dir.path().to_path_buf()];

    // Env desligando: nenhum candidato, mesmo com arquivo ao lado.
    assert!(candidate_paths(Some("off"), &dirs).is_empty());
    assert!(candidate_paths(Some("nenhum"), &dirs).is_empty());
    assert!(candidate_paths(Some(""), &dirs).is_empty());

    // Sem env: sons-minecraft.zip antes da pasta assets genérica.
    let candidates = candidate_paths(None, &dirs);
    assert_eq!(candidates.len(), 2);
    assert!(candidates[0].ends_with("sons-minecraft.zip"));
    assert!(candidates[1].ends_with("assets"));

    // Env com caminho: ele vem primeiro.
    let explicit = dir.path().join("meus-sons");
    let candidates = candidate_paths(Some(explicit.to_str().unwrap()), &dirs);
    assert_eq!(candidates[0], explicit);
}

#[test]
fn assets_so_com_texturas_nao_bloqueia_o_proximo() {
    let dir = TempDir::new("so-texturas");
    dir.write("assets/minecraft/textures/block/stone.png", b"png falso");
    dir.write("sons-minecraft/sounds/random/click.ogg", FIXTURE_OGG);
    // Mesmo tentando assets primeiro, o carregador segue adiante.
    let candidates = vec![
        dir.path().join("assets"),
        dir.path().join("sons-minecraft"),
    ];
    let pack = load_first(&candidates, RATE).expect("acha o pacote de sons");
    assert!(pack.source().contains("sons-minecraft"), "{}", pack.source());
    assert_eq!(pack.files_indexed(), 1);
}

#[test]
fn motor_usa_externo_e_mantem_fallback() {
    let dir = TempDir::new("motor");
    dir.write("sons/sounds/random/click.ogg", FIXTURE_OGG);
    dir.write("sons/sounds/ambient/weather/rain1.ogg", FIXTURE_OGG);
    let pack = load_from_path(&dir.path().join("sons"), RATE).unwrap();

    // Prova o motor/mixer real, sem depender de saída física do executor.
    let mut engine = AudioEngine::without_output_for_qa(dir.path().join("audio.cfg"));
    assert!(!engine.output_active);
    engine.attach_sound_pack(pack);
    assert!(engine.sound_pack_source().is_some());

    // Clique externo toca (voz nasce no mixer).
    engine.play(Sound::UiClick, 0.8);
    assert_eq!(engine.active_voices(), 1);
    // Evento sem arquivo: síntese procedural, também toca.
    engine.play(Sound::Explosion, 0.8);
    assert_eq!(engine.active_voices(), 2);
    // Mudo continua mandando nos dois caminhos.
    engine.config.muted = true;
    engine.play(Sound::UiClick, 0.8);
    assert_eq!(engine.active_voices(), 2);
    engine.config.muted = false;

    // Chuva externa em loop: uma voz só, reajustar não duplica.
    engine.set_rain(0.8);
    let voices = engine.active_voices();
    engine.set_rain(0.4);
    engine.set_rain(0.9);
    assert_eq!(engine.active_voices(), voices);
    engine.update(0.05);
}

/// Hash falso distinto (40 hex) para montar `objects/xx/hash`.
fn fake_hash(n: u8) -> String {
    format!("{n:02x}").repeat(20)
}

fn index_json(entries: &[(&str, &str)]) -> String {
    let objects: Vec<String> = entries
        .iter()
        .map(|(logical, hash)| {
            format!(r#""minecraft/{logical}":{{"hash":"{hash}","size":1}}"#)
        })
        .collect();
    format!(r#"{{"objects":{{{}}}}}"#, objects.join(","))
}

fn write_object(dir: &TempDir, root: &str, hash: &str, bytes: &[u8]) {
    dir.write(&format!("{root}/objects/{}/{hash}", &hash[..2]), bytes);
}

#[test]
fn troncos_modernos_e_voz_por_especie() {
    // Só arquivos que existem de verdade no vanilla 1.21.1:
    // clique é random/click_stereo (random/click saiu), vidro
    // quebrando é random/glass, e cada mob tem o arquivo dele.
    let dir = TempDir::new("modernos");
    for rel in [
        "sons/sounds/random/click_stereo.ogg",
        "sons/sounds/random/glass1.ogg",
        "sons/sounds/dig/stone1.ogg",
        "sons/sounds/mob/pig/say1.ogg",
        "sons/sounds/mob/sheep/say1.ogg",
        "sons/sounds/mob/rabbit/idle1.ogg",
        "sons/sounds/mob/zombie/say1.ogg",
        "sons/sounds/mob/spider/say1.ogg",
        "sons/sounds/mob/endermen/idle1.ogg",
        "sons/sounds/mob/villager/idle1.ogg",
        "sons/sounds/mob/irongolem/walk1.ogg",
        "sons/sounds/mob/blaze/breathe1.ogg",
        "sons/sounds/mob/ghast/moan1.ogg",
        "sons/sounds/mob/wither_skeleton/idle1.ogg",
        "sons/sounds/mob/zombified_piglin/zpig1.ogg",
    ] {
        dir.write(rel, FIXTURE_OGG);
    }
    let pack = load_from_path(&dir.path().join("sons"), RATE).unwrap();
    assert_eq!(
        pack.chosen_file(Sound::UiClick, 0).as_deref(),
        Some("sounds/random/click_stereo.ogg"),
        "clique moderno nao pode cair no procedural"
    );
    assert_eq!(
        pack.chosen_file(Sound::BlockBreak(Material::Glass), 0).as_deref(),
        Some("sounds/random/glass1.ogg")
    );
    assert_eq!(
        pack.chosen_file(Sound::BlockPlace(Material::Glass), 0).as_deref(),
        Some("sounds/dig/stone1.ogg"),
        "colocar vidro e pedra no vanilla"
    );
    // Cada espécie ouve a própria voz, não porco/zumbi genérico.
    let esperado = [
        (MobVoice::Pig, "sounds/mob/pig/say1.ogg"),
        (MobVoice::Sheep, "sounds/mob/sheep/say1.ogg"),
        (MobVoice::Rabbit, "sounds/mob/rabbit/idle1.ogg"),
        (MobVoice::Zombie, "sounds/mob/zombie/say1.ogg"),
        (MobVoice::Spider, "sounds/mob/spider/say1.ogg"),
        (MobVoice::Enderman, "sounds/mob/endermen/idle1.ogg"),
        (MobVoice::Villager, "sounds/mob/villager/idle1.ogg"),
        (MobVoice::IronGolem, "sounds/mob/irongolem/walk1.ogg"),
        (MobVoice::Blaze, "sounds/mob/blaze/breathe1.ogg"),
        (MobVoice::Ghast, "sounds/mob/ghast/moan1.ogg"),
        (MobVoice::WitherSkeleton, "sounds/mob/wither_skeleton/idle1.ogg"),
        (MobVoice::ZombifiedPiglin, "sounds/mob/zombified_piglin/zpig1.ogg"),
    ];
    for (voice, file) in esperado {
        assert_eq!(
            pack.chosen_file(Sound::MobAmbient(voice), 0).as_deref(),
            Some(file),
            "especie {voice:?}"
        );
    }
}

#[test]
fn dois_indices_parciais_mesclam_pela_maior_cobertura() {
    // Cenário do "alguns sons não mudaram": o índice NOVO (27)
    // lista muita coisa mas quase nada foi baixado (só o
    // clique existe em objects/); o antigo (26) está completo.
    // Antes o 27 ganhava por ser o primeiro com >0 sons.
    let dir = TempDir::new("dois-indices");
    let h_click = fake_hash(0xa1);
    let h_custom_b = fake_hash(0xa2);
    let h_json27 = fake_hash(0xa3);
    let h_stone = fake_hash(0xb1);
    let h_grass = fake_hash(0xb2);
    let h_sheep = fake_hash(0xb3);
    let h_rabbit = fake_hash(0xb4);
    let h_custom_a = fake_hash(0xb5);
    let h_json26 = fake_hash(0xb6);
    let h_ausente = fake_hash(0xee);
    for hash in [&h_click, &h_custom_b, &h_stone, &h_grass, &h_sheep, &h_rabbit, &h_custom_a] {
        write_object(&dir, "assets", hash, FIXTURE_OGG);
    }
    write_object(
        &dir,
        "assets",
        &h_json27,
        br#"{"ui.button.click":{"sounds":[{"name":"custom/b"}]}}"#,
    );
    write_object(
        &dir,
        "assets",
        &h_json26,
        br#"{"ui.button.click":{"sounds":[{"name":"custom/a"}]}}"#,
    );
    // 27: lista clique + ovelha + pedra, mas só clique/custom
    // existem de verdade (ovelha/pedra apontam p/ hash ausente).
    dir.write(
        "assets/indexes/27.json",
        index_json(&[
            ("sounds/random/click_stereo.ogg", &h_click),
            ("sounds/custom/b.ogg", &h_custom_b),
            ("sounds/mob/sheep/say1.ogg", &h_ausente),
            ("sounds/dig/stone1.ogg", &h_ausente),
            ("sounds.json", &h_json27),
        ])
        .as_bytes(),
    );
    dir.write(
        "assets/indexes/26.json",
        index_json(&[
            ("sounds/dig/stone1.ogg", &h_stone),
            ("sounds/step/grass1.ogg", &h_grass),
            ("sounds/mob/sheep/say1.ogg", &h_sheep),
            ("sounds/mob/rabbit/idle1.ogg", &h_rabbit),
            ("sounds/custom/a.ogg", &h_custom_a),
            ("sounds.json", &h_json26),
        ])
        .as_bytes(),
    );

    let pack = load_from_path(&dir.path().join("assets"), RATE).unwrap();
    // Primário é o 26 (maior cobertura), 27 só completa buracos.
    assert!(pack.source().contains("indice 26.json"), "fonte: {}", pack.source());
    assert!(pack.source().contains("27.json"), "fonte: {}", pack.source());
    // União dos arquivos dos dois índices.
    assert_eq!(pack.files_indexed(), 7);
    assert_eq!(
        pack.chosen_file(Sound::MobAmbient(MobVoice::Sheep), 0).as_deref(),
        Some("sounds/mob/sheep/say1.ogg")
    );
    assert_eq!(
        pack.chosen_file(Sound::MobAmbient(MobVoice::Rabbit), 0).as_deref(),
        Some("sounds/mob/rabbit/idle1.ogg")
    );
    // sounds.json coerente com o primário (26): custom/a, não o
    // custom/b do índice parcial.
    assert_eq!(
        pack.chosen_file(Sound::UiClick, 0).as_deref(),
        Some("sounds/custom/a.ogg")
    );
    // Cobertura da mescla >= a do melhor índice sozinho.
    assert!(pack.events_covered() >= 13, "cobertura {}", pack.events_covered());
    let diag = pack.diagnostics().join("\n");
    assert!(diag.contains("indice 27.json:"), "diag:\n{diag}");
    assert!(diag.contains("ausentes em objects/"), "diag:\n{diag}");
    assert!(diag.contains("sounds.json usado: o do indice primario 26.json"), "diag:\n{diag}");
}

#[test]
fn zip_com_dois_indices_parciais_tambem_mescla() {
    let h_click = fake_hash(0xc1);
    let h_stone = fake_hash(0xc2);
    let h_sheep = fake_hash(0xc3);
    let h_ausente = fake_hash(0xdd);
    let index27 = index_json(&[
        ("sounds/random/click_stereo.ogg", &h_click),
        ("sounds/mob/sheep/say1.ogg", &h_ausente),
    ]);
    let index26 = index_json(&[
        ("sounds/dig/stone1.ogg", &h_stone),
        ("sounds/mob/sheep/say1.ogg", &h_sheep),
    ]);
    let dir = TempDir::new("zip-dois-indices");
    let zip = make_zip(&[
        ("assets/indexes/27.json", index27.as_bytes()),
        ("assets/indexes/26.json", index26.as_bytes()),
        (&format!("assets/objects/{}/{h_click}", &h_click[..2]), FIXTURE_OGG),
        (&format!("assets/objects/{}/{h_stone}", &h_stone[..2]), FIXTURE_OGG),
        (&format!("assets/objects/{}/{h_sheep}", &h_sheep[..2]), FIXTURE_OGG),
    ]);
    let path = dir.write("assets.zip", &zip);
    let pack = load_from_path(&path, RATE).unwrap();
    assert!(pack.source().contains("indice 26.json"), "fonte: {}", pack.source());
    assert_eq!(pack.files_indexed(), 3, "uniao dos dois indices do zip");
    assert_eq!(
        pack.chosen_file(Sound::UiClick, 0).as_deref(),
        Some("sounds/random/click_stereo.ogg"),
        "clique que so o indice parcial tinha entra pela mescla"
    );
    assert_eq!(
        pack.chosen_file(Sound::MobAmbient(MobVoice::Sheep), 0).as_deref(),
        Some("sounds/mob/sheep/say1.ogg")
    );
}

#[test]
fn relatorio_diz_o_que_fica_procedural_e_por_que() {
    let dir = TempDir::new("relatorio");
    dir.write("pack/assets/minecraft/sounds/random/click_stereo.ogg", FIXTURE_OGG);
    // sounds.json tem explosão apontando p/ arquivo ausente e
    // não tem trovão nem os demais eventos.
    dir.write(
        "pack/assets/minecraft/sounds.json",
        br#"{"entity.generic.explode":{"sounds":[{"name":"custom/boom"}]}}"#,
    );
    let pack = load_from_path(&dir.path().join("pack"), RATE).unwrap();
    let report = pack.procedural_report().join("\n");
    assert!(report.contains("sounds.json tem o evento mas o arquivo"), "{report}");
    assert!(report.contains("explosao"), "{report}");
    assert!(report.contains("sounds.json sem o evento"), "{report}");
    assert!(report.contains("trovao"), "{report}");
    assert!(report.contains("mob ovelha"), "{report}");
    assert!(report.contains("procedural por desenho"), "{report}");
    assert!(report.contains("ambiente dia"), "{report}");
    assert!(report.contains("musica"), "{report}");
    // O clique coberto não aparece como procedural.
    assert!(!report.contains("clique UI"), "{report}");
}

#[test]
fn decode_quebrado_nomeia_evento_e_cai_para_variante_boa() {
    let dir = TempDir::new("decode-variante");
    dir.write("sons/sounds/dig/stone1.ogg", b"lixo, nao e ogg");
    dir.write("sons/sounds/dig/stone2.ogg", FIXTURE_OGG);
    dir.write("sons/sounds/random/click_stereo.ogg", b"lixo tambem");
    let mut pack = load_from_path(&dir.path().join("sons"), RATE).unwrap();
    // Seed 0 sorteia stone1 (quebrada): tem que tocar stone2 em
    // vez de voltar ao procedural, e o aviso nomeia os dois.
    assert!(pack.samples_for(Sound::BlockBreak(Material::Stone), 0).is_some());
    let failures = pack.decode_failures().join("\n");
    assert!(failures.contains("quebrar pedra"), "{failures}");
    assert!(failures.contains("sounds/dig/stone1.ogg"), "{failures}");
    // Sem variante boa: procedural, mas nomeando clique/arquivo.
    assert!(pack.samples_for(Sound::UiClick, 0).is_none());
    let failures = pack.decode_failures().join("\n");
    assert!(failures.contains("clique UI"), "{failures}");
    assert!(failures.contains("click_stereo"), "{failures}");
}

#[test]
fn candidato_parcial_nao_cala_o_completo() {
    // Pacote parcial primeiro na ordem de nomes, completo
    // depois: quem ganha é o de maior cobertura de eventos.
    let dir = TempDir::new("candidato-parcial");
    dir.write("parcial/sounds/random/click_stereo.ogg", FIXTURE_OGG);
    dir.write("completo/sounds/dig/stone1.ogg", FIXTURE_OGG);
    dir.write("completo/sounds/step/grass1.ogg", FIXTURE_OGG);
    dir.write("completo/sounds/mob/sheep/say1.ogg", FIXTURE_OGG);
    dir.write("completo/sounds/random/click_stereo.ogg", FIXTURE_OGG);
    let candidates = vec![
        dir.path().join("parcial"),
        dir.path().join("completo"),
    ];
    let pack = load_first(&candidates, RATE).expect("acha pacote");
    assert!(pack.source().contains("completo"), "fonte: {}", pack.source());
    assert!(pack.events_covered() > 1);
}

#[test]
fn pacote_moderno_completo_cobre_todos_os_eventos() {
    // Um arquivo de cada tronco primário real do vanilla
    // 102 eventos anteriores mais um por instrumento musical.
    let dir = TempDir::new("completo");
    for rel in [
        "sons/sounds/dig/grass1.ogg",
        "sons/sounds/dig/sand1.ogg",
        "sons/sounds/dig/wood1.ogg",
        "sons/sounds/dig/stone1.ogg",
        "sons/sounds/random/glass1.ogg",
        "sons/sounds/dig/snow1.ogg",
        "sons/sounds/dig/cloth1.ogg",
        "sons/sounds/step/grass1.ogg",
        "sons/sounds/step/sand1.ogg",
        "sons/sounds/step/wood1.ogg",
        "sons/sounds/step/stone1.ogg",
        "sons/sounds/step/snow1.ogg",
        "sons/sounds/step/cloth1.ogg",
        "sons/sounds/random/eat1.ogg",
        "sons/sounds/damage/hit1.ogg",
        "sons/sounds/random/orb.ogg",
        "sons/sounds/random/levelup.ogg",
        "sons/sounds/random/click_stereo.ogg",
        "sons/sounds/block/wooden_door/open1.ogg",
        "sons/sounds/block/chest/open.ogg",
        "sons/sounds/block/barrel/open1.ogg",
        "sons/sounds/block/barrel/close1.ogg",
        "sons/sounds/block/sweet_berry_bush/break1.ogg",
        "sons/sounds/block/sweet_berry_bush/place1.ogg",
        "sons/sounds/item/sweet_berries/pick_from_bush1.ogg",
        "sons/sounds/entity/player/hurt/berrybush_hurt1.ogg",
        "sons/sounds/ambient/weather/thunder1.ogg",
        "sons/sounds/ambient/weather/rain1.ogg",
        "sons/sounds/portal/portal.ogg",
        "sons/sounds/random/explode1.ogg",
        "sons/sounds/mob/enderdragon/growl1.ogg",
        "sons/sounds/mob/pig/say1.ogg",
        "sons/sounds/mob/sheep/say1.ogg",
        "sons/sounds/mob/rabbit/idle1.ogg",
        "sons/sounds/mob/zombie/say1.ogg",
        "sons/sounds/mob/spider/say1.ogg",
        "sons/sounds/mob/endermen/idle1.ogg",
        "sons/sounds/mob/villager/idle1.ogg",
        "sons/sounds/mob/irongolem/walk1.ogg",
        "sons/sounds/mob/blaze/breathe1.ogg",
        "sons/sounds/mob/ghast/moan1.ogg",
        "sons/sounds/mob/wither_skeleton/idle1.ogg",
        "sons/sounds/mob/zombified_piglin/zpig1.ogg",
        "sons/sounds/random/fuse.ogg",
        "sons/sounds/random/bow.ogg",
        "sons/sounds/item/shield/block.ogg",
        "sons/sounds/item/shield/break.ogg",
        "sons/sounds/mob/skeleton/say1.ogg",
        "sons/sounds/mob/creeper/say1.ogg",
        "sons/sounds/mob/cow/say1.ogg",
        "sons/sounds/mob/chicken/say1.ogg",
        "sons/sounds/mob/wolf/bark1.ogg",
        "sons/sounds/entity/witch/ambient1.ogg",
        "sons/sounds/entity/witch/drink1.ogg",
        "sons/sounds/entity/witch/throw1.ogg",
        "sons/sounds/entity/witch/hurt1.ogg",
        "sons/sounds/entity/witch/death1.ogg",
        "sons/sounds/item/bucket/fill1.ogg",
        "sons/sounds/item/bucket/empty1.ogg",
        "sons/sounds/item/bucket/fill_lava1.ogg",
        "sons/sounds/item/bucket/empty_lava1.ogg",
        "sons/sounds/random/fizz.ogg",
        "sons/sounds/liquid/splash.ogg",
        "sons/sounds/liquid/swim1.ogg",
        "sons/sounds/ambient/underwater/enter1.ogg",
        "sons/sounds/ambient/underwater/exit1.ogg",
        "sons/sounds/mob/squid/ambient1.ogg",
        "sons/sounds/mob/glow_squid/ambient1.ogg",
    ] {
        dir.write(rel, FIXTURE_OGG);
    }
    use jogo_voxel::note_block::Instrument;
    let mut entries=Instrument::ALL.into_iter().enumerate().map(|(n,i)|{
        dir.write(&format!("sons/sounds/fixture/note_{n}.ogg"),FIXTURE_OGG);
        format!("\"{}\":{{\"sounds\":[\"fixture/note_{n}\"]}}",i.event()[0])
    }).collect::<Vec<_>>().join(",");
    dir.write("sons/sounds/qa/armadillo.ogg", FIXTURE_OGG);
    for name in ["ambient","hurt","death","converted_to_zombie"]{
        dir.write(&format!("sons/sounds/custom/husk/{name}.ogg"),FIXTURE_OGG);
        entries.push_str(&format!(",\"entity.husk.{name}\":{{\"sounds\":[\"custom/husk/{name}\"]}}"));
    }
    for name in ["ambient","hurt","death"]{
        dir.write(&format!("sons/sounds/custom/stray/{name}.ogg"),FIXTURE_OGG);
        entries.push_str(&format!(",\"entity.stray.{name}\":{{\"sounds\":[\"custom/stray/{name}\"]}}"));
    }
    for (event,name) in [("entity.lingering_potion.throw","throw"),("entity.splash_potion.break","break")]{
        dir.write(&format!("sons/sounds/custom/lingering/{name}.ogg"),FIXTURE_OGG);
        entries.push_str(&format!(",\"{event}\":{{\"sounds\":[\"custom/lingering/{name}\"]}}"));
    }
    let extra=later_sound_events();
    for (n,(_,event)) in extra.iter().enumerate(){
        dir.write(&format!("sons/sounds/fixture/extended_{n}.ogg"),FIXTURE_OGG);
        entries.push_str(&format!(",\"{event}\":{{\"sounds\":[\"fixture/extended_{n}\"]}}"));
    }
    dir.write("sons/sounds.json",format!(r#"{{"entity.armadillo.ambient":{{"sounds":["qa/armadillo"]}},{entries}}}"#).as_bytes());
    let mut pack = load_from_path(&dir.path().join("sons"), RATE).unwrap();
    let expected=102+Instrument::ALL.len()+extra.len();
    assert_eq!(pack.events_covered(), pack.events_total());
    assert_eq!(pack.events_total(), expected);
    assert!(pack.has_rain());
    for (n,i) in Instrument::ALL.into_iter().enumerate(){
        assert_eq!(pack.chosen_file(Sound::NoteBlock(i,12),0),Some(format!("sounds/fixture/note_{n}.ogg")));
    }
    for (n,(sound,_)) in extra.into_iter().enumerate(){
        assert_eq!(pack.chosen_file(sound,0),Some(format!("sounds/fixture/extended_{n}.ogg")));
    }
    let report = pack.procedural_report().join("\n");
    assert!(report.contains(&format!("todos os {expected} eventos")), "{report}");
}

#[test]
fn audio_balde_asset_cache_e_fallback_sem_terceiros() {
    use jogo_voxel::block::FluidKind;
    let dir = TempDir::new("balde-cache");
    let root = dir.path().join("sons");
    let events = [
        (Sound::BucketFill(FluidKind::Water), "item/bucket/fill1"),
        (Sound::BucketEmpty(FluidKind::Water), "item/bucket/empty1"),
        (Sound::BucketFill(FluidKind::Lava), "item/bucket/fill_lava1"),
        (Sound::BucketEmpty(FluidKind::Lava), "item/bucket/empty_lava1"),
        (Sound::WaterEvaporate, "random/fizz"),
    ];
    for (_, stem) in events { dir.write(&format!("sons/sounds/{stem}.ogg"), FIXTURE_OGG); }
    let mut pack = load_from_path(&root, RATE).unwrap();
    for (event, stem) in events {
        let chosen = pack.chosen_file(event, 17).unwrap();
        assert!(chosen.ends_with(&format!("{stem}.ogg")), "{chosen}");
        let a = pack.samples_for(event, 17).expect("decodifica mock próprio");
        std::fs::remove_file(root.join(format!("sounds/{stem}.ogg"))).unwrap();
        let b = pack.samples_for(event, 17).expect("toca após excluir arquivo já carregado");
        assert_eq!(a,b);
    }
    assert!(pack.decode_failures().is_empty());
    dir.write("parcial/sounds/random/click.ogg", FIXTURE_OGG);
    let mut partial = load_from_path(&dir.path().join("parcial"), RATE).unwrap();
    assert!(partial.samples_for(Sound::BucketFill(FluidKind::Water), 17).is_none());
    // Prova o motor/mixer real, sem depender de saída física do executor.
    let mut engine = AudioEngine::without_output_for_qa(dir.path().join("audio.cfg"));
    assert!(!engine.output_active);
    engine.attach_sound_pack(partial);
    engine.play(Sound::BucketFill(FluidKind::Water), 1.0);
    assert_eq!(engine.active_voices(), 1, "usa fallback procedural");
}

#[test]
fn musica_local_vorbis_fila_pasta_zip_e_mixer(){
    use jogo_voxel::{music_stream::{StreamState,BLOCK_FRAMES,QUEUE_BLOCKS},audio::Mixer};
    let dir=TempDir::new("music-local");
    dir.write("pack/sounds/music/game/own-sine.ogg",FIXTURE_OGG);
    dir.write("pack/sounds/music/menu/ignore.ogg",b"not ogg");
    dir.write("pack/sounds/random/click.ogg",FIXTURE_OGG);
    let zip=make_zip(&[("assets/minecraft/sounds/music/game/own-sine.ogg",FIXTURE_OGG),("assets/minecraft/sounds/music/menu/ignore.ogg",b"not ogg")]);
    dir.write("pack.zip",&zip);
    let mut results=Vec::new();
    for path in [dir.path().join("pack"),dir.path().join("pack.zip")]{
        let pack=load_from_path(&path,RATE).unwrap();
        let(name,mut music)=pack.local_music(12345).unwrap();
        assert_eq!(name,"sounds/music/game/own-sine.ogg");
        // O fio possui a origem, inclusive Arc do ZIP; não depende
        // do catálogo ou do cache de efeitos depois de iniciado.
        drop(pack);
        let mut frames=Vec::new();
        let deadline=std::time::Instant::now()+std::time::Duration::from_secs(10);
        loop{
            if let Some(f)=music.next_frame(){assert_eq!(f[0].to_bits(),f[1].to_bits());frames.push(f);}
            else{match music.state(){
                StreamState::Ended=>break,
                StreamState::Failed(e)=>panic!("{e}"),
                _=>std::thread::yield_now(),
            }}
            assert!(std::time::Instant::now()<deadline);
        }
        assert!((7500..=10000).contains(&frames.len()));
        results.push(frames);
    }
    assert_eq!(results[0],results[1]);
    let pack=load_from_path(&dir.path().join("pack"),RATE).unwrap();
    let(_,stream)=pack.local_music(0).unwrap();
    let mut mixer=Mixer::new(RATE);mixer.set_loop(false,vec![0.25;16],1.);
    mixer.set_local_music(stream,1.);
    assert!(!mixer.has_loop(false));
    let mut output=Vec::new();let deadline=std::time::Instant::now()+std::time::Duration::from_secs(10);
    loop{
        let mut f=[0.;2];mixer.render_stereo(&mut f);
        match mixer.local_music_state().unwrap(){
            StreamState::Ended=>break,
            StreamState::Playing=>output.push(f),
            StreamState::Failed(e)=>panic!("{e}"),
            StreamState::Waiting=>std::thread::yield_now(),
        }
        assert!(std::time::Instant::now()<deadline);
    }
    assert_eq!(output.len(),results[0].len());
    for(f,source)in output.iter().zip(&results[0]){
        for ch in 0..2{
            let x=source[ch];assert_eq!(f[ch].to_bits(),(x/(1.+x.abs())*1.5).clamp(-1.,1.).to_bits());
        }
    }
    mixer.stop_local_music();assert!(mixer.local_music_state().is_none());
    println!("MUSIC_LOCAL_PACK_MIXER_OK sources=2 frames={} queue={} block={} prior_loop=0",output.len(),QUEUE_BLOCKS,BLOCK_FRAMES);
}

/// Sinal próprio, 61,25s: ffmpeg -f lavfi -i
/// 'aevalsrc=0.35*sin(2*PI*440*t)|0.2*sin(2*PI*660*t):s=8000:d=61.25'
/// -c:a libvorbis -q:a -1. Não faz parte de pacotes do jogo.
#[test]
fn musica_original_nao_trunca_60s_e_preserva_estereo_real(){
    use jogo_voxel::music_stream::{MusicStream,StreamState};
    const STEREO:&[u8]=include_bytes!("fixtures/music_own_stereo_61s.ogg");
    let mut oracle=lewton::inside_ogg::OggStreamReader::new(std::io::Cursor::new(STEREO)).unwrap();
    assert_eq!(oracle.ident_hdr.audio_sample_rate,8000);
    assert_eq!(oracle.ident_hdr.audio_channels,2);
    let mut music=MusicStream::start(||Ok(STEREO.to_vec()),8000).unwrap();
    let deadline=std::time::Instant::now()+std::time::Duration::from_secs(20);
    let mut count=0usize;let mut different=0usize;
    while let Some(packet)=oracle.read_dec_packet_itl().unwrap(){
        for frame in packet.chunks_exact(2){
            let actual=loop{
                if let Some(f)=music.next_frame(){break f;}
                assert_eq!(music.state(),&StreamState::Waiting);
                assert!(std::time::Instant::now()<deadline);
                std::thread::yield_now();
            };
            assert_eq!(actual[0].to_bits(),(frame[0]as f32/32768.).to_bits());
            assert_eq!(actual[1].to_bits(),(frame[1]as f32/32768.).to_bits());
            count+=1;different+=usize::from(frame[0]!=frame[1]);
        }
    }
    loop{
        assert!(music.next_frame().is_none());
        if music.state()==&StreamState::Ended{break;}
        assert_eq!(music.state(),&StreamState::Waiting);
        assert!(std::time::Instant::now()<deadline);
        std::thread::yield_now();
    }
    assert!(count>480000);
    assert!(different>count*9/10);
    println!("MUSIC_LONG_STEREO_OK frames={count} distinct={different} rate=8000");
}

#[test]
fn jukebox_stream_event_indexado_canais_independentes(){
    use jogo_voxel::{audio::{Mixer,RecordKey,MAX_LOCAL_RECORDS},dimension::Dimension,math::IVec3,music_stream::StreamState};
    let dir=TempDir::new("record-stream");
    dir.write("pack/assets/minecraft/sounds/records/own-one.ogg",FIXTURE_OGG);
    dir.write("pack/assets/minecraft/sounds/records/own-two.ogg",FIXTURE_OGG);
    dir.write("pack/assets/minecraft/sounds.json",br#"{"music_disc.qa":{"sounds":[{"name":"minecraft:records/own-two","stream":true}]}}"#);
    let pack=load_from_path(&dir.path().join("pack"),RATE).unwrap();
    let (name,a)=pack.stream_local_event("minecraft:music_disc.qa",Some("sounds/records/own-one.ogg"),0).unwrap();
    assert_eq!(name,"sounds/records/own-two.ogg");
    let (name,b)=pack.stream_local_event("music_disc.other",Some("sounds/records/own-one.ogg"),0).unwrap();
    assert_eq!(name,"sounds/records/own-one.ogg");
    assert!(pack.stream_local_event("music_disc.missing",Some("../secret.ogg"),0).is_none());
    assert!(pack.stream_local_event("other:music",None,0).is_none());
    let k=RecordKey{dimension:Dimension::Overworld,at:IVec3::new(1,160,1)};
    let other=RecordKey{dimension:Dimension::Infernal,..k};
    let mut mixer=Mixer::new(RATE);
    mixer.set_loop(false,vec![0.1;16],1.); // música de fundo existente
    assert!(mixer.start_record(k,a,[0.5,0.7]));
    assert!(mixer.start_record(other,b,[0.3,0.2]));
    assert!(mixer.has_loop(false));assert!(mixer.record_gain(k,[0.4,0.4]));
    let deadline=std::time::Instant::now()+std::time::Duration::from_secs(10);
    let mut played=[false;2];
    while !played.iter().all(|v|*v){
        let mut out=[0.;2];mixer.render_stereo(&mut out);
        for (i,key) in [k,other].into_iter().enumerate(){
            match mixer.record_state(key).unwrap(){
                StreamState::Playing=>played[i]=true,
                StreamState::Failed(e)=>panic!("{e}"),
                _=>{}
            }
        }
        assert!(std::time::Instant::now()<deadline);std::thread::yield_now();
    }
    assert!(mixer.stop_record(k));assert!(!mixer.stop_record(k));
    assert!(mixer.record_state(other).is_some());assert!(mixer.has_loop(false));
    let mut keys=vec![other];
    for i in 0..MAX_LOCAL_RECORDS{
        let key=RecordKey{at:IVec3::new(i as i32+10,160,1),..k};
        let (_,stream)=pack.stream_local_event("music_disc.qa",None,0).unwrap();
        let accepted=mixer.start_record(key,stream,[0.5,0.5]);
        assert_eq!(accepted,i+1<MAX_LOCAL_RECORDS);
        if accepted{keys.push(key);}
    }
    let(_,replacement)=pack.stream_local_event("music_disc.qa",None,0).unwrap();
    assert!(mixer.start_record(other,replacement,[0.2,0.2]));
    mixer.stop_all_records();
    for key in keys{assert!(mixer.record_state(key).is_none());}
    assert!(mixer.has_loop(false));
    println!("MUSIC_RECORD_STREAM_OK json=1 fallback=1 dimensions=2 stopped=1 cap=4 replace=1 ambient_kept=1 missing=2");
}

#[test]
fn musica_retomada_fase_exata_e_fim_sem_pcm_inventado(){
    use jogo_voxel::music_stream::{MusicStream,StreamState};
    fn drain(mut stream:MusicStream)->Vec<[f32;2]>{
        let mut frames=Vec::new();let deadline=std::time::Instant::now()+std::time::Duration::from_secs(15);
        loop{
            if let Some(f)=stream.next_frame(){frames.push(f);}
            else{match stream.state(){
                StreamState::Ended=>break,
                StreamState::Failed(e)=>panic!("{e}"),
                _=>std::thread::yield_now(),
            }}
            assert!(std::time::Instant::now()<deadline);
        }
        frames
    }
    const STEREO:&[u8]=include_bytes!("fixtures/music_own_stereo_61s.ogg");
    let full=drain(MusicStream::start(||Ok(STEREO.to_vec()),8000).unwrap());
    let tail=drain(MusicStream::start_at(||Ok(STEREO.to_vec()),8000,400003).unwrap());
    assert_eq!(tail,full[400003..]);assert_eq!(tail.len(),89997);
    let all=drain(MusicStream::start(||Ok(FIXTURE_OGG.to_vec()),44100).unwrap());
    let resampled=drain(MusicStream::start_at(||Ok(FIXTURE_OGG.to_vec()),44100,137).unwrap());
    assert_eq!(resampled,all[137..]);
    assert!(drain(MusicStream::start_at(||Ok(FIXTURE_OGG.to_vec()),44100,30000).unwrap()).is_empty());
    assert!(MusicStream::start_at(||Ok(FIXTURE_OGG.to_vec()),44100,u64::MAX).is_err());
    println!("MUSIC_RESUME_OK long_skip=400003 long_tail=89997 resample_offset=137 beyond_end=0 oversized_rejected=1");
}

#[test]
fn jukebox_pause_preserva_pcm_e_nao_congela_ambiente(){
    use jogo_voxel::{audio::{Mixer,RecordKey},dimension::Dimension,math::IVec3,music_stream::MusicStream};
    const STEREO:&[u8]=include_bytes!("fixtures/music_own_stereo_61s.ogg");
    let mut oracle=lewton::inside_ogg::OggStreamReader::new(std::io::Cursor::new(STEREO)).unwrap();
    let mut expected=Vec::new();
    while expected.len()<2{
        let samples=oracle.read_dec_packet_itl().unwrap().unwrap();
        for f in samples.chunks_exact(2){
            expected.push([f[0],f[1]].map(|v|{let x=v as f32/32768.;(x/(1.+x.abs())*1.5).clamp(-1.,1.)}));
        }
    }
    let key=RecordKey{dimension:Dimension::Overworld,at:IVec3::new(1,160,1)};
    let mut mixer=Mixer::new(8000);
    assert!(mixer.start_record(key,MusicStream::start(||Ok(STEREO.to_vec()),8000).unwrap(),[1.,1.]));
    let deadline=std::time::Instant::now()+std::time::Duration::from_secs(10);
    let mut first=[0.;2];
    while mixer.record_frames(key)==Some(0){
        mixer.render_stereo(&mut first);assert!(std::time::Instant::now()<deadline);
        std::thread::yield_now();
    }
    assert_eq!(first,expected[0]);assert_eq!(mixer.record_frames(key),Some(1));
    mixer.pause_records(true);
    let mut paused=vec![1.;8192];mixer.render_stereo(&mut paused);
    assert!(paused.iter().all(|&f|f==0.));assert_eq!(mixer.record_frames(key),Some(1));
    mixer.pause_records(false);
    let mut second=[0.;2];mixer.render_stereo(&mut second);
    assert_eq!(second,expected[1]);assert_eq!(mixer.record_frames(key),Some(2));
    // Ambiente continua seu próprio tempo e ganho durante a pausa.
    mixer.set_loop(false,vec![0.1;16],1.);
    mixer.pause_records(true);
    mixer.render_stereo(&mut paused);
    assert!(paused.iter().any(|&f|f!=0.));assert_eq!(mixer.record_frames(key),Some(2));
    assert!(mixer.has_loop(false));mixer.stop_all_records();
    assert_eq!(mixer.record_frames(key),None);assert!(mixer.has_loop(false));
    println!("MUSIC_RECORD_PAUSE_OK first=1 paused_frames=4096 resumed=2 pcm_exact=1 ambient_kept=1 stopped=1");
}

#[test]
fn barril_open_close_usam_eventos_locais_distintos_e_ausencia_silenciosa(){
    // Reusa o seno próprio da fixture; nenhum asset original é incluído.
    let dir=TempDir::new("barrel-audio");
    dir.write("pack/assets/minecraft/sounds/custom/barrel_open.ogg",FIXTURE_OGG);
    dir.write("pack/assets/minecraft/sounds/custom/barrel_close.ogg",FIXTURE_OGG);
    dir.write("pack/assets/minecraft/sounds/block/chest/open.ogg",FIXTURE_OGG);
    dir.write("pack/assets/minecraft/sounds.json",br#"{
       "block.barrel.open":{"sounds":[{"name":"custom/barrel_open","volume":0.75}]},
       "block.barrel.close":{"sounds":[{"name":"custom/barrel_close","volume":0.50}]}
    }"#);
    let mut p=load_from_path(&dir.path().join("pack"),RATE).unwrap();
    assert_eq!(p.chosen_file(Sound::BarrelOpen,0).as_deref(),Some("sounds/custom/barrel_open.ogg"));
    assert_eq!(p.chosen_file(Sound::BarrelClose,0).as_deref(),Some("sounds/custom/barrel_close.ogg"));
    assert_eq!(p.chosen_file(Sound::Chest,0).as_deref(),Some("sounds/block/chest/open.ogg"));
    let (open,g0)=p.samples_for(Sound::BarrelOpen,0).unwrap();let (close,g1)=p.samples_for(Sound::BarrelClose,0).unwrap();
    assert!(!open.is_empty()&&!close.is_empty());
    // O motor aplica o mesmo ganho aleatório determinístico por seed aos
    // dois eventos (0,92..1,00); o volume do manifesto preserva a razão.
    assert!((0.69..=0.75).contains(&g0));assert!((0.46..=0.50).contains(&g1));
    assert!((g0/g1-1.5).abs()<0.0001);
    let missing=TempDir::new("barrel-missing-close");
    missing.write("pack/sounds/block/barrel/open1.ogg",FIXTURE_OGG);
    missing.write("pack/sounds/block/chest/open.ogg",FIXTURE_OGG);
    let p=load_from_path(&missing.path().join("pack"),RATE).unwrap();
    assert_eq!(p.chosen_file(Sound::BarrelOpen,0).as_deref(),Some("sounds/block/barrel/open1.ogg"));
    assert!(p.chosen_file(Sound::BarrelClose,0).is_none());
    let report=p.procedural_report();assert!(report.iter().any(|line|line.contains("silencio por falta de recurso local")&&line.contains("barril fechando")));
    assert!(!report.iter().any(|line|line.starts_with("procedural")&&line.contains("barril fechando")));
    assert!(jogo_voxel::audio::synth(Sound::BarrelOpen,RATE,1).is_empty());
    assert!(jogo_voxel::audio::synth(Sound::BarrelClose,RATE,1).is_empty());
    println!("BARREL_LOCAL_AUDIO_OK open=1 close=1 chest_unchanged=1 volume=2 direct_stem=1 missing_close=1 silence=2");
}


#[test]
fn sweet_berry_local_audio_exact_stems_and_grass_reuse(){
    let dir=TempDir::new("sweet-berry-audio");
    let paths=[
      (Sound::BerryPick,"item/sweet_berries/pick_from_bush1"),
      (Sound::BerryHurt,"entity/player/hurt/berrybush_hurt1"),
      (Sound::BlockBreak(Material::BerryBush),"block/sweet_berry_bush/break1"),
      (Sound::BlockPlace(Material::BerryBush),"block/sweet_berry_bush/place1"),
      (Sound::BlockHit(Material::BerryBush),"step/grass1"),
      (Sound::Step(Material::BerryBush),"step/grass1"),
    ];
    for (_,path) in paths{dir.write(&format!("pack/sounds/{path}.ogg"),FIXTURE_OGG);}
    dir.write("pack/sounds/dig/grass1.ogg",FIXTURE_OGG);
    dir.write("pack/sounds/damage/hit1.ogg",FIXTURE_OGG);
    let mut p=load_from_path(&dir.path().join("pack"),RATE).unwrap();
    for (sound,path) in paths{
        assert_eq!(p.chosen_file(sound,0),Some(format!("sounds/{path}.ogg")));
        assert!(!p.samples_for(sound,0).unwrap().0.is_empty());
        assert!(jogo_voxel::audio::synth(sound,RATE,1).is_empty());
    }
    let missing=TempDir::new("sweet-berry-missing-pick");
    missing.write("pack/sounds/dig/grass1.ogg",FIXTURE_OGG);
    let p=load_from_path(&missing.path().join("pack"),RATE).unwrap();
    assert!(p.chosen_file(Sound::BerryPick,0).is_none());
    println!("SWEET_BERRY_LOCAL_AUDIO_OK exact=4 grass_reuse=2 decoded=6 missing_silent=1");
}

#[test]
fn bruxa_eventos_locais_separados_e_fallback_silencioso(){
    use jogo_voxel::audio::MobVoice;
    let dir=TempDir::new("witch-audio");
    // Fixture generated from our test tone, never Minecraft audio.
    let pairs=[
        (Sound::MobAmbient(MobVoice::Witch),"ambient1"),
        (Sound::WitchDrink,"drink1"),(Sound::WitchThrow,"throw1"),
        (Sound::WitchHurt,"hurt1"),(Sound::WitchDeath,"death1"),
    ];
    for (sound,file) in pairs{
        dir.write(&format!("pack/assets/minecraft/sounds/entity/witch/{file}.ogg"),FIXTURE_OGG);
        assert!(jogo_voxel::audio::synth(sound,RATE,1).is_empty());
    }
    let mut p=load_from_path(&dir.path().join("pack"),RATE).unwrap();
    for (sound,file) in pairs{
        assert_eq!(p.chosen_file(sound,0).as_deref(),Some(format!("sounds/entity/witch/{file}.ogg").as_str()));
        let (samples,_)=p.samples_for(sound,0).unwrap();assert!(!samples.is_empty());
    }
    println!("WITCH_LOCAL_AUDIO_OK local_events=5 synthesized=0 distinct_paths=5");
}

#[test]
fn note_block_local_event_fixed_pitch_no_jitter_and_no_synthetic_fallback(){
    use jogo_voxel::note_block::Instrument as I;
    let dir=TempDir::new("note-local");
    dir.write("pack/assets/minecraft/sounds/custom/note.ogg",FIXTURE_OGG);
    dir.write("pack/assets/minecraft/sounds.json",br#"{ "block.note_block.harp":{"sounds":[{"name":"custom/note","volume":0.75}]}, "block.note_block.imitate.ender_dragon":{"sounds":["custom/note"]} }"#);
    let mut p=load_from_path(&dir.path().join("pack"),RATE).unwrap();
    let (low,g0)=p.samples_for(Sound::NoteBlock(I::Harp,0),0).unwrap();
    let (mid,g1)=p.samples_for(Sound::NoteBlock(I::Harp,12),7).unwrap();
    let (high,g2)=p.samples_for(Sound::NoteBlock(I::Harp,24),19).unwrap();
    assert_eq!([g0,g1,g2],[0.75;3]);
    assert!((low.len()as isize-2*mid.len()as isize).abs()<=2);
    assert!((mid.len()as isize-2*high.len()as isize).abs()<=2);
    assert_eq!(p.samples_for(Sound::NoteBlock(I::Harp,0),44),Some((low,0.75)));
    // Todos os 25 semitons: comprimento reamostrado segundo a razão
    // musical independente, ganho constante e duas seeds equivalentes.
    for n in 0..25u8{
        let want=(mid.len() as f64 / 2f64.powf((f64::from(n)-12.)/12.)).round() as isize;
        let a=p.samples_for(Sound::NoteBlock(I::Harp,n),1).unwrap();
        assert!((a.0.len() as isize-want).abs()<=2,"nota {n}");
        assert_eq!(a.1,0.75);assert_eq!(p.samples_for(Sound::NoteBlock(I::Harp,n),31),Some(a));
    }
    assert_eq!(p.samples_for(Sound::NoteBlock(I::Dragon,0),1),p.samples_for(Sound::NoteBlock(I::Dragon,24),2));
    assert!(p.samples_for(Sound::NoteBlock(I::Bass,12),0).is_none());
    assert!(p.samples_for(Sound::NoteBlock(I::Harp,25),0).is_none());
    assert!(jogo_voxel::audio::synth(Sound::NoteBlock(I::Harp,12),RATE,0).is_empty());
    let all=I::ALL.into_iter().map(|i|format!("\"{}\":{{\"sounds\":[\"custom/note\"]}}",i.event()[0])).collect::<Vec<_>>().join(",");
    dir.write("pack/assets/minecraft/sounds.json",format!("{{{all}}}").as_bytes());
    let mut p=load_from_path(&dir.path().join("pack"),RATE).unwrap();
    for i in I::ALL{let a=p.samples_for(Sound::NoteBlock(i,0),1).unwrap();let b=p.samples_for(Sound::NoteBlock(i,24),2).unwrap();
        if i.tunable(){assert!((a.0.len()as isize-4*b.0.len()as isize).abs()<=4);}
        else{assert_eq!(a,b);}
        assert!(jogo_voxel::audio::synth(Sound::NoteBlock(i,12),RATE,0).is_empty());
    }
    println!("NOTE_LOCAL_AUDIO_OK semitone=25 octaves=2 no_jitter=1 head_unpitched=1 missing=1 invalid=1 fixture_only=1 instruments={}",I::ALL.len());
}

#[test]
fn husk_eventos_originais_sem_sintese(){
    use jogo_voxel::audio::MobVoice;
    let dir=TempDir::new("husk-audio");
    let pairs=[(Sound::MobAmbient(MobVoice::Husk),"ambient"),(Sound::HuskHurt,"hurt"),(Sound::HuskDeath,"death"),(Sound::HuskConvert,"converted_to_zombie")];
    for (sound,name) in pairs{
        dir.write(&format!("pack/assets/minecraft/sounds/custom/husk/{name}.ogg"),FIXTURE_OGG);
        assert!(jogo_voxel::audio::synth(sound,RATE,1).is_empty());
    }
    dir.write("pack/assets/minecraft/sounds.json",br#"{"entity.husk.ambient":{"sounds":["custom/husk/ambient"]},"entity.husk.hurt":{"sounds":["custom/husk/hurt"]},"entity.husk.death":{"sounds":["custom/husk/death"]},"entity.husk.converted_to_zombie":{"sounds":["custom/husk/converted_to_zombie"]}}"#);
    let mut p=load_from_path(&dir.path().join("pack"),RATE).unwrap();
    for (sound,name) in pairs{
        assert_eq!(p.chosen_file(sound,0).as_deref(),Some(format!("sounds/custom/husk/{name}.ogg").as_str()));
        assert!(!p.samples_for(sound,0).unwrap().0.is_empty());
    }
    println!("HUSK_LOCAL_AUDIO_OK events=4 synthetic_fallback=0 distinct=4");
}
#[test]
fn stray_eventos_locais_sem_sintese(){
    use jogo_voxel::audio::MobVoice;
    let dir=TempDir::new("stray-audio");
    let pairs=[(Sound::MobAmbient(MobVoice::Stray),"ambient"),(Sound::StrayHurt,"hurt"),(Sound::StrayDeath,"death")];
    for (sound,name) in pairs{
        dir.write(&format!("pack/assets/minecraft/sounds/custom/stray/{name}.ogg"),FIXTURE_OGG);
        assert!(jogo_voxel::audio::synth(sound,RATE,1).is_empty());
    }
    dir.write("pack/assets/minecraft/sounds.json",br#"{"entity.stray.ambient":{"sounds":["custom/stray/ambient"]},"entity.stray.hurt":{"sounds":["custom/stray/hurt"]},"entity.stray.death":{"sounds":["custom/stray/death"]}}"#);
    let mut p=load_from_path(&dir.path().join("pack"),RATE).unwrap();
    for (sound,name) in pairs{
        assert_eq!(p.chosen_file(sound,0).as_deref(),Some(format!("sounds/custom/stray/{name}.ogg").as_str()));
        assert!(!p.samples_for(sound,0).unwrap().0.is_empty());
    }
    println!("STRAY_AUDIO_OK events=3 synthesized=0");
}

#[test]
fn lingering_sons_locais_sem_sintese(){
    let dir=TempDir::new("lingering-audio");
    let pairs=[(Sound::LingeringThrow,"throw"),(Sound::LingeringBreak,"break")];
    for (sound,name) in pairs{
        dir.write(&format!("pack/assets/minecraft/sounds/custom/lingering/{name}.ogg"),FIXTURE_OGG);
        assert!(jogo_voxel::audio::synth(sound,RATE,1).is_empty());
    }
    dir.write("pack/assets/minecraft/sounds.json",br#"{"entity.lingering_potion.throw":{"sounds":["custom/lingering/throw"]},"entity.splash_potion.break":{"sounds":["custom/lingering/break"]}}"#);
    let mut p=load_from_path(&dir.path().join("pack"),RATE).unwrap();
    for (sound,name) in pairs{
        assert_eq!(p.chosen_file(sound,0).as_deref(),Some(format!("sounds/custom/lingering/{name}.ogg").as_str()));
        assert!(!p.samples_for(sound,0).unwrap().0.is_empty());
    }
    println!("LINGERING_AUDIO_OK events=2 synthesized=0");
}
