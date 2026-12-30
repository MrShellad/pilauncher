# `ore-auth` (L2)

Microsoft Official OAuth 2.0 Device Code + Xbox Live (XBL) + XSTS + Minecraft Services authentication, silent token refresh, Xbox PeopleHub friends, and Mojang cosmetics/skin adapter.

- **Layer**: L2 Infrastructure Adapter.
- **Public Contract**: `MicrosoftAuthProvider` (implementing `ore_ports::AuthProvider`) and `resolve_msa_client_id` (`ORE_MSA_CLIENT_ID` runtime/dotenv injection without hardcoded third-party client IDs).
- **Dependency Boundary**: Depends on `ore-domain`, `ore-ports`, `reqwest`, `tokio`, and `serde`. All secrets are wrapped in `Redacted<T>` and never emitted to logs or errors; forbids cross-L2 dependencies and UI crates.
