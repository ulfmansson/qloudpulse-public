# frozen_string_literal: true

module QloudpulseApi
  module Generated
    module Models
      # What kind of change. Without it, the source's kind. This list is what the route takes; it may take more in /v1, so a client that reads events back must expect types it does not know.
      EventType = {
        Release: "release",
        Deploy: "deploy",
        Incident: "incident",
        Config: "config",
        Other: "other"
      }.freeze
    end
  end
end
