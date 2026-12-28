fn main() -> Result<(), Box<dyn std::error::Error>> {
    cellweft::run(shelf_check::application())
}
