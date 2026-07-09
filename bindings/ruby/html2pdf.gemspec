Gem::Specification.new do |spec|
  spec.name    = "html2pdf"
  spec.version = "0.1.0"
  spec.summary = "Convert HTML/CSS to PDF — no browser, no WebKit, no dependencies"
  spec.authors = ["sec0ndhand"]
  spec.license = "MIT"

  spec.files = Dir["lib/**/*.rb", "ext/**/*.{rs,toml}", "Cargo.*"]
  spec.require_paths = ["lib"]

  spec.extensions = ["ext/html2pdf/Cargo.toml"]
  spec.required_ruby_version = ">= 3.1"

  spec.add_dependency "rb_sys", "~> 0.9"
end
