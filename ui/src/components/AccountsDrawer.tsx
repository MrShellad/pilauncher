import { Drawer } from "nsh-oreui";
import type { AccountDto } from "ore/launcher";
import { useFocusScope } from "../focus";
import { t } from "../i18n";
import { AccountsPage } from "../pages/AccountsPage";

interface AccountsDrawerProps {
  open: () => boolean;
  onClose: () => void;
  accounts: () => AccountDto[];
  onRequestLogin: () => void;
  onSelectAccount: (id: string) => void;
}

/**
 * Left-docked, slim Bedrock 1.27 SocialDrawer-style Account & Xbox Friends drawer:
 * - Narrowed 396pt width with flush edge-to-edge body (no bottom footer bar, no premature cutoff).
 * - Fixed top user account block + full-height scrollable Xbox Live friends list below.
 * - Delegates sign-in cleanly to the single unified global `MicrosoftLoginDialog`.
 */
export function AccountsDrawer(props: AccountsDrawerProps) {
  useFocusScope(
    {
      id: "drawer.accounts",
      trap: true,
      onBack: props.onClose,
      legend: () => [
        { action: "confirm", label: t("common.confirm") },
        { action: "back", label: t("legend.close_drawer") },
      ],
    },
    props.open,
  );

  return (
    <Drawer
      open={props.open()}
      side="left"
      width={396}
      flushBody={true}
      accessibilityLabel={t("accounts.drawer_a11y")}
      onOpenChange={({ open }) => {
        if (!open) props.onClose();
      }}
    >
      <AccountsPage
        accounts={props.accounts}
        onClose={props.onClose}
        onRequestLogin={props.onRequestLogin}
        onSelectAccount={props.onSelectAccount}
      />
    </Drawer>
  );
}
