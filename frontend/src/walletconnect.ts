/**
 * Zero-custody WalletConnect bridge (Golden Path, v0.2.0).
 *
 * Uses the official @walletconnect/ethereum-provider SDK (QR modal + deep links
 * to mobile wallets such as the Uniswap app). NockNock never holds keys: the
 * sovereign wallet signs in the paired wallet app with biometrics; this module
 * only proposes pre-built transactions from the worker payload engine.
 *
 * Requires a free Reown project id (https://cloud.reown.com) provided via
 * VITE_WALLETCONNECT_PROJECT_ID. Without it the connect surface degrades to an
 * explicit setup hint — everything else in the dashboard keeps working.
 */
import { EthereumProvider } from '@walletconnect/ethereum-provider';
import { createWalletSession } from './walletSession';

type EthereumProviderInstance = InstanceType<typeof EthereumProvider>;

const PROJECT_ID: string = import.meta.env.VITE_WALLETCONNECT_PROJECT_ID || '';
const BASE_CHAIN_ID = 8453; // Base mainnet

export const walletConnectConfigured = (): boolean => PROJECT_ID.trim().length > 0;

// One pairing for the whole page (walletSession.ts): the provider is made again after an
// unpair or a failed start-up, and every surface reads the same account.
const session = createWalletSession<EthereumProviderInstance>(() => {
  if (!walletConnectConfigured()) {
    return Promise.reject(
      new Error(
        'WalletConnect is not configured. Set VITE_WALLETCONNECT_PROJECT_ID (free Reown project id) and rebuild.',
      ),
    );
  }
  return EthereumProvider.init({
    projectId: PROJECT_ID.trim(),
    chains: [BASE_CHAIN_ID],
    showQrModal: true,
    metadata: {
      name: 'NockNock',
      description: 'Sovereign Asset State Room - Golden Path execution',
      url: typeof window !== 'undefined' ? window.location.origin : 'https://nocknock.xyz',
      // Shown by the wallet app when it asks to pair (#89). Same origin as the dashboard.
      icons: typeof window !== 'undefined' ? [`${window.location.origin}/icons/icon-192.png`] : [],
    },
  });
});

export const getProvider = (): Promise<EthereumProviderInstance> => session.getProvider();

/** Pair (or resume) a session; resolves with the connected account. */
export const connectWallet = (): Promise<string> => session.connect();

/** End the pairing; the next PAIR starts from a new provider. */
export const disconnectWallet = (): Promise<void> => session.disconnect();

/** The paired account as every surface of the page sees it, and its change feed. */
export const pairedAccount = (): string | undefined => session.account();
export const subscribePairedAccount = (listener: () => void): (() => void) => session.subscribe(listener);

export function connectedAccount(provider: EthereumProviderInstance): string | undefined {
  return provider.accounts?.[0];
}

/**
 * Dispatch one pre-built transaction to the paired wallet for biometric signing.
 * Refuses to send if the paired wallet is not the sovereign wallet the payload
 * was built for (zero-custody: wrong-wallet proposals never reach the signer).
 */
export async function sendClaimTransaction(
  tx: { to: string; data: string; value: string },
  sovereignWallet: string,
): Promise<string> {
  const provider = await getProvider();
  if (!provider.session) throw new Error('No paired wallet session - connect first');
  const account: string | undefined = provider.accounts?.[0];
  if (!account || account.toLowerCase() !== sovereignWallet.toLowerCase()) {
    throw new Error(
      `Paired wallet ${account ?? 'unknown'} is not the sovereign wallet ${sovereignWallet}. Disconnect and pair the wallet that holds the keys.`,
    );
  }
  const hash: string = await provider.request({
    method: 'eth_sendTransaction',
    params: [{ from: account, to: tx.to, data: tx.data, value: tx.value || '0x0' }],
  });
  return hash;
}
