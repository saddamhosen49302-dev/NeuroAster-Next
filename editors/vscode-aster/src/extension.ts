import * as vscode from 'vscode';
import {
LanguageClient,
LanguageClientOptions,
ServerOptions,
} from 'vscode-languageclient/node';

let client: LanguageClient | undefined;

export function activate(context: vscode.ExtensionContext) {
const config = vscode.workspace.getConfiguration('aster');
const serverCommand = config.get<string>('lsp.path', 'aster-lsp');

const serverOptions: ServerOptions = {
run: { command: serverCommand },
debug: { command: serverCommand },
};

const clientOptions: LanguageClientOptions = {
documentSelector: [{ scheme: 'file', language: 'aster' }],
synchronize: {
  fileEvents: vscode.workspace.createFileSystemWatcher('**/*.aster'),
},
};

client = new LanguageClient(
'asterLanguageServer',
'Aster Language Server',
serverOptions,
clientOptions
);

client.start().catch((err) => {
vscode.window.showWarningMessage(`Aster LSP failed to start: ${err}`);
});

const boardStatus = vscode.window.createStatusBarItem(vscode.StatusBarAlignment.Left, 100);
const activeBoard = config.get<string>('target.board', 'native');
boardStatus.text = `$(chip) Aster: ${activeBoard}`;
boardStatus.tooltip = 'Active Aster Compilation Target';
boardStatus.show();
context.subscriptions.push(boardStatus);
}

export async function deactivate(): Promise<void> {
if (client) {
const activeClient = client;
client = undefined;
await activeClient.stop();
}
}