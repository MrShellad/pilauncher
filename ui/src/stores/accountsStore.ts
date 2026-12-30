import { signal } from "nsh";
import { accountsBridge, type AccountDto } from "../bridge";

export interface AccountsStore {
  initialAccounts: AccountDto[];
  accounts: ReturnType<typeof signal<AccountDto[]>>;
  accountsDrawerOpen: ReturnType<typeof signal<boolean>>;
  microsoftLoginOpen: ReturnType<typeof signal<boolean>>;
  microsoftLoginLaunchPrompt: ReturnType<typeof signal<boolean>>;
  activeAccount: () => AccountDto | null;
  refreshAccounts: () => void;
  handleSelectAccount: (id: string) => void;
  handleLogoutAccount: (id: string) => void;
  openAccountsDrawer: () => void;
  openMicrosoftLogin: (forLaunchPrompt?: boolean) => void;
}

export function createAccountsStore(onAccountsMutated: () => void): AccountsStore {
  const initialAccounts = accountsBridge.list();
  const accounts = signal<AccountDto[]>(initialAccounts);
  const accountsDrawerOpen = signal(false);
  const microsoftLoginOpen = signal(false);
  const microsoftLoginLaunchPrompt = signal(false);

  const activeAccount = (): AccountDto | null => {
    const list = accounts();
    return list.find((a) => a.isActive) ?? list[0] ?? null;
  };

  const refreshAccounts = () => {
    try {
      accounts.set(accountsBridge.list());
      onAccountsMutated();
    } catch {
      // Keep previous list on transient bridge error.
    }
  };

  const handleSelectAccount = (id: string) => {
    accounts.set(accountsBridge.setActive(id));
    onAccountsMutated();
  };

  const handleLogoutAccount = (id: string) => {
    accounts.set(accountsBridge.logout(id));
    onAccountsMutated();
  };

  const openAccountsDrawer = () => {
    refreshAccounts();
    accountsDrawerOpen.set(true);
  };

  const openMicrosoftLogin = (forLaunchPrompt = false) => {
    accountsDrawerOpen.set(false);
    microsoftLoginLaunchPrompt.set(forLaunchPrompt);
    microsoftLoginOpen.set(true);
  };

  return {
    initialAccounts,
    accounts,
    accountsDrawerOpen,
    microsoftLoginOpen,
    microsoftLoginLaunchPrompt,
    activeAccount,
    refreshAccounts,
    handleSelectAccount,
    handleLogoutAccount,
    openAccountsDrawer,
    openMicrosoftLogin,
  };
}
