# frozen_string_literal: true

module QloudpulseApi
  module Generated
    module Models
      # `receiving`: its data is arriving. `waiting`: connected, its first data not in yet. `failing`: see `problem`. `checked`: a connection read with a key, whose key passed its latest check; nothing records when its data last arrived. `unknown`: what would tell could not be read just now. A word a later version adds reads as `unknown`.
      ConnectionDetailStatus = {
        Receiving: "receiving",
        Waiting: "waiting",
        Failing: "failing",
        Checked: "checked",
        Unknown: "unknown"
      }.freeze
    end
  end
end
