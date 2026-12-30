# `ore-edition-bedrock` (L2)

Post-MVP placeholder adapter implementing `ore_ports::EditionRuntime` for `GameEdition::Bedrock`, validating architectural isolation between Java Edition and future Bedrock Edition support.

- **Layer**: L2 Edition Runtime Adapter.
- **Public Contract**: `BedrockEditionRuntime` implementing `ore_ports::EditionRuntime` (currently returning structured `OreError::Unsupported` responses).
- **Dependency Boundary**: Depends only on `ore-domain`, `ore-ports`, and `async-trait`. Zero dependency on `ore-edition-java` or any UI crate.
