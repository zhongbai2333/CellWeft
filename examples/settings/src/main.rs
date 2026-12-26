fn main() -> Result<(), Box<dyn std::error::Error>> {
    cellweft::run(cellweft_catalog::settings())
}
