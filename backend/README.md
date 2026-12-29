# vsc-recent-projects

Finds recent folders and workspaces in the history of VS Code, VS Code Insiders, VSCodium and
Code OSS, and keeps the list of pinned projects. Codepick runs it as a helper and reads its
JSON.

    vsc-recent-projects list --limit 100
    vsc-recent-projects pin --path FOLDER --editor code --kind folder
    vsc-recent-projects unpin --path FOLDER --editor code --kind folder

It comes from omarchy-vscode-projects 0.6.0, a plugin for the Omarchy desktop and the
predecessor of Codepick. That project is no longer online. The pins still live in its file,
`~/.config/omarchy/vscode-projects.json`, so nobody lost them. License: [MIT](LICENSE).
