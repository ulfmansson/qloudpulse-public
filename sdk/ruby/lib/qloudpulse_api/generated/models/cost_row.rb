# frozen_string_literal: true

require "microsoft_kiota_abstractions"

module QloudpulseApi
  module Generated
    module Models
      # One period and group: the columns grouped by are present, the others are not.
      class CostRow
        include MicrosoftKiotaAbstractions::Parsable
        include MicrosoftKiotaAbstractions::AdditionalDataHolder

        # Stores additional data not described in the OpenAPI description found when deserializing. Can be used for serialization as well.
        attr_accessor :additional_data

        # What was billed, before discounts and commitments, as the bill holds it, never rounded.
        attr_accessor :billed_cost

        # The row's currency, ISO 4217; empty where the bill names none.
        attr_accessor :billing_currency

        # Present when grouped by it: the row's value, or null where the bill names none.
        attr_accessor :charge_category

        # What it cost once discounts and commitments are applied; the billed cost where the bill gives no effective cost.
        attr_accessor :effective_cost

        # The day, `YYYY-MM-DD`, or with `grain=month` the month, `YYYY-MM`, in UTC.
        attr_accessor :period

        # Present when grouped by `ProviderName`: the provider's key in the catalogue, as `/v1/connections` gives it (`aws`, `azure`, `google`, `digitalocean`, `datadog`, `anthropic`), for a `ProviderName` the bill holds: `AWS` and `Amazon Web Services` are `aws`, `Microsoft` and `Azure` are `azure`, `Google Cloud` is `google`, `DigitalOcean` is `digitalocean`, `Datadog` is `datadog`, `Anthropic` is `anthropic`. Null for a cloud the catalogue does not connect, such as one only an uploaded FOCUS file holds. A key added later is a new value, so read one you do not know as no key.
        attr_accessor :provider

        # Present when grouped by it: the row's value, or null where the bill names none.
        attr_accessor :provider_name

        # Present when grouped by it: the row's value, or null where the bill names none.
        attr_accessor :region_id

        # Present when grouped by it: the row's value, or null where the bill names none.
        attr_accessor :service_name

        # Present when grouped by it: the row's value, or null where the bill names none.
        attr_accessor :sub_account_id

        # Instantiates a new CostRow and sets the default values.
        # @return a void
        def initialize
          @additional_data = {}
        end

        # Creates a new instance of the appropriate class based on discriminator value
        # @param parse_node The parse node to use to read the discriminator value and create the object
        # @return a cost_row
        def self.create_from_discriminator_value(parse_node)
          raise StandardError, "parse_node cannot be null" if parse_node.nil?

          CostRow.new
        end

        # The deserialization information for the current model
        # @return a i_dictionary
        def get_field_deserializers
          {
            "BilledCost" => ->(n) { @billed_cost = n.get_string_value },
            "BillingCurrency" => ->(n) { @billing_currency = n.get_string_value },
            "ChargeCategory" => ->(n) { @charge_category = n.get_string_value },
            "EffectiveCost" => ->(n) { @effective_cost = n.get_string_value },
            "period" => ->(n) { @period = n.get_string_value },
            "provider" => ->(n) { @provider = n.get_string_value },
            "ProviderName" => ->(n) { @provider_name = n.get_string_value },
            "RegionId" => ->(n) { @region_id = n.get_string_value },
            "ServiceName" => ->(n) { @service_name = n.get_string_value },
            "SubAccountId" => ->(n) { @sub_account_id = n.get_string_value }
          }
        end

        # Serializes information the current object
        # @param writer Serialization writer to use to serialize this model
        # @return a void
        def serialize(writer)
          raise StandardError, "writer cannot be null" if writer.nil?

          writer.write_string_value("BilledCost", @billed_cost)
          writer.write_string_value("BillingCurrency", @billing_currency)
          writer.write_string_value("ChargeCategory", @charge_category)
          writer.write_string_value("EffectiveCost", @effective_cost)
          writer.write_string_value("period", @period)
          writer.write_string_value("provider", @provider)
          writer.write_string_value("ProviderName", @provider_name)
          writer.write_string_value("RegionId", @region_id)
          writer.write_string_value("ServiceName", @service_name)
          writer.write_string_value("SubAccountId", @sub_account_id)
          writer.write_additional_data(@additional_data)
        end
      end
    end
  end
end
