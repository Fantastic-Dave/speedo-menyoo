fn main() {
    let a: Vec<String> = std::env::args().collect();
    let n = |i: usize| a[i].parse::<f32>().unwrap();
    for l in speedo_menyoo::preview_dump(n(1) as u32, n(2), n(3), n(4), n(5) as i32, n(6) as u32, n(7) as u32) {
        println!("{l}");
    }
}
