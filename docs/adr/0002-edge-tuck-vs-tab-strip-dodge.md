# Separate Edge-Tuck (Default) from Tab-Strip Dodge

Previously, enabling `auto_hide_edge` defaulted to `"tab-strip"` mode, which kept the Island visible when idle and only hid it when the cursor approached the top 48px browser tab band — the exact opposite of what users expect from "Auto-Hide at Top Edge". We made **Edge-Tuck** (`"always"`, hidden when idle and revealed on top-edge hover) the default mode of `auto_hide_edge`, and explicitly separated **Tab-Strip Dodge** (`"tab-strip"`) as a clearly labeled alternate sub-mode so both workflows remain available without confusing users.
