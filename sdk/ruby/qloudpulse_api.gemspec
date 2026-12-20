# frozen_string_literal: true

require_relative "lib/qloudpulse_api/version"

Gem::Specification.new do |spec|
  spec.name = "qloudpulse_api" # a proposed name until the RubyGems account is made
  spec.version = QloudpulseApi::VERSION
  spec.summary = "A Ruby library for qloudpulse's public API (/v1), generated with Kiota from the contract. Preview."
  spec.description = "Kiota's generated client for qloudpulse's /v1 API with a thin layer: one constructor for a qpk_ " \
                     "or qpev_ token sent to one host only, every refusal a Problem, 429s waited out, deprecation reported."
  spec.authors = ["qloudpulse"]
  spec.email = ["support@qloudpulse.com"]
  spec.homepage = "https://github.com/qloudpulse/qloudpulse-public/tree/main/sdk/ruby"
  spec.license = "Apache-2.0"
  spec.required_ruby_version = ">= 3.3"
  spec.metadata = {
    "source_code_uri" => "https://github.com/qloudpulse/qloudpulse-public/tree/main/sdk/ruby",
    "bug_tracker_uri" => "https://github.com/qloudpulse/qloudpulse-public/issues",
    "changelog_uri" => "https://github.com/qloudpulse/qloudpulse-public/blob/main/sdk/ruby/CHANGELOG.md",
    "rubygems_mfa_required" => "true"
  }
  spec.files = Dir["lib/**/*.rb", "README.md", "CHANGELOG.md"]
  spec.require_paths = ["lib"]

  # Kiota's Ruby runtime, pinned to the version Kiota 1.40.0 generates for.
  %w[microsoft_kiota_abstractions microsoft_kiota_faraday microsoft_kiota_serialization_json
     microsoft_kiota_serialization_text microsoft_kiota_serialization_form
     microsoft_kiota_serialization_multipart].each do |gem|
    spec.add_dependency gem, "0.27.0"
  end
  spec.add_dependency "faraday", "~> 2.7"
end
