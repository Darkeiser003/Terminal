<script lang="ts">
    // Integración con Windows (11-12, Romen): WTerminal como terminal del
    // sistema. Abrir desde otros programas (`wterminal open`), abrir aquí como
    // administrador, «terminal» en el buscador, las asociaciones de scripts
    // (ejecutar no es editar: cada verbo por separado) y el sudo de Windows.
    // La terminal predeterminada (13-12, Romen: «no podemos incluir funciones
    // que funcionaran en una pequeña parte de los equipos solo»): solo sale
    // cuando la parte del sistema (WinSlim) registró su servidor de traspaso
    // (`wterminalReceives`); si no, Windows no deja elegir WTerminal y el
    // bloque solo confundiría. Siempre está la orden `:default-terminal`. Lo del registro se aplica al momento y se lee
    // de vuelta (`platform/windows_shell_extras.rs`); lo demás son
    // preferencias del borrador de Ajustes. Las casillas que tocan el
    // registro llevan «integration» en su data-testid: la prueba de «todas
    // las casillas» no las toca.
    import { app } from "../lib/appState.svelte";
    import * as api from "../lib/api";
    import type { DefaultTerminalHandoff, Preferences, WindowsIntegrationStatus, WindowsSudoStatus } from "../lib/types";
    import {
        ASSOCIATION_VERBS,
        associationChecked,
        associationItem,
        associationLocked,
        defaultTerminalLabel,
        parseRunCommands,
        templatePreview,
        type AssociationVerb,
    } from "../lib/windows-integration";

    let {
        status,
        draft,
        onstatus,
    }: {
        status: WindowsIntegrationStatus;
        draft: Preferences;
        /** El estado que devolvió el backend tras un cambio en el registro. */
        onstatus: (next: WindowsIntegrationStatus) => void;
    } = $props();

    let busy = $state<string | null>(null);
    let message = $state("");

    const extras = $derived(status.extras);
    const terminalLabel = $derived(defaultTerminalLabel(extras.defaultTerminal.choice));
    const runCommands = $derived(parseRunCommands(draft.scriptRunCommands ?? ""));
    const editorPreview = $derived(templatePreview(draft.associationEditor ?? "", "C:\\scripts\\ejemplo.py"));

    async function setItem(item: string, enabled: boolean): Promise<void> {
        if (busy) return;
        busy = item;
        message = "";
        try {
            onstatus(await api.setWindowsIntegrationItem(item, enabled));
            message = app.t("settings.windowsIntegrationUpdated", "Integración de Windows actualizada para el usuario actual.");
        } catch (error) {
            message = String(error);
        } finally {
            busy = null;
        }
    }

    function verbLabel(verb: AssociationVerb): string {
        switch (verb) {
            case "run": return app.t("integration.verbRun", "Ejecutar en WTerminal");
            case "open": return app.t("integration.verbOpen", "Abrir con WTerminal");
            default: return app.t("settings.assocDefault", "Doble clic");
        }
    }

    // El sudo de Windows (13-12): WTerminal lo usa para reintentar como
    // administrador cuando no hay gsudo; solo «en línea» escribe en la misma
    // pestaña. Se lee al montar y se puede activar desde aquí (pide el UAC).
    let sudo = $state<WindowsSudoStatus | null>(null);
    $effect(() => {
        void api.windowsSudoStatus().then((value) => (sudo = value)).catch(() => (sudo = null));
    });
    const sudoModeText = $derived.by(() => {
        if (!sudo) return "";
        // Claves propias: «settings.windowsSudoInline/NewWindow/Missing» son
        // las palabras cortas del resumen de Permisos (SettingsPanel) y aquí
        // salían «en línea» a secas en vez de la frase.
        if (!sudo.available) return app.t("settings.windowsSudoStateMissing", "Este Windows no trae sudo (llega con Windows 11 24H2); WTerminal usa gsudo.");
        switch (sudo.mode) {
            case "normal": return app.t("settings.windowsSudoStateInline", "Activado en línea: los reintentos como administrador se ven en la misma pestaña.");
            case "forceNewWindow": return app.t("settings.windowsSudoStateNewWindow", "Activado en una ventana nueva: WTerminal prefiere gsudo o el modo en línea.");
            case "disableInput": return app.t("settings.windowsSudoNoInput", "Activado sin entrada: WTerminal prefiere gsudo o el modo en línea.");
            default: return app.t("settings.windowsSudoOff", "Desactivado.");
        }
    });
    // WTerminal como terminal predeterminada (15-12): se aplica al momento en
    // el registro y se lee de vuelta. «default-terminal-admin» pide el UAC.
    let handoff = $state<DefaultTerminalHandoff | null>(null);
    $effect(() => {
        void api.defaultTerminalStatus().then((value) => (handoff = value)).catch(() => (handoff = null));
    });

    async function setHandoff(item: "default-terminal" | "default-terminal-admin", enabled: boolean): Promise<void> {
        if (busy) return;
        busy = item;
        message = "";
        try {
            handoff = item === "default-terminal"
                ? await api.setDefaultTerminal(enabled)
                : await api.setDefaultTerminalAdmin(enabled);
            // «Ahora: …» sale del estado general de la integración.
            onstatus(await api.getWindowsIntegration());
            message = app.t("settings.windowsIntegrationUpdated", "Integración de Windows actualizada para el usuario actual.");
        } catch (error) {
            message = String(error);
            handoff = await api.defaultTerminalStatus().catch(() => handoff);
        } finally {
            busy = null;
        }
    }

    // El banner es una preferencia (se guarda con Ajustes) y además pone o
    // quita al momento su paso en las shells, si el traspaso está encendido.
    async function setHandoffBanner(enabled: boolean): Promise<void> {
        draft.handoffBanner = enabled;
        if (!handoff?.enabled || busy) return;
        busy = "default-terminal-banner";
        try {
            onstatus(await api.setWindowsIntegrationItem("default-terminal-banner", enabled));
            handoff = await api.defaultTerminalStatus();
        } catch (error) {
            message = String(error);
        } finally {
            busy = null;
        }
    }

    async function openWindowsSetting(): Promise<void> {
        try {
            await api.openDefaultTerminalSettings();
        } catch (error) {
            message = String(error);
        }
    }

    async function enableSudo(): Promise<void> {
        if (busy) return;
        busy = "sudo";
        message = "";
        try {
            sudo = await api.enableWindowsSudo();
            message = app.t("settings.windowsSudoDone", "sudo de Windows activado en línea.");
        } catch (error) {
            message = String(error);
        } finally {
            busy = null;
        }
    }

    // Lo que se activa se puede quitar (15-12): con sudo activo en cualquier
    // modo, «Desactivar» lo apaga (`sudo config --enable disable`, con UAC).
    async function disableSudo(): Promise<void> {
        if (busy) return;
        busy = "sudo";
        message = "";
        try {
            sudo = await api.disableWindowsSudo();
            message = app.t("settings.windowsSudoDisabledDone", "sudo de Windows desactivado.");
        } catch (error) {
            message = String(error);
        } finally {
            busy = null;
        }
    }

</script>

<div class="windows-integration" data-testid="settings-windows-integration">
    <div class="heading">
        <strong>{app.t("settings.externalOpen", "Abrir desde otros programas")}</strong>
        <span>{app.t("settings.externalOpenHint", "El Explorador, el sistema y cualquier programa piden pestañas con «wterminal open» (carpeta, shell, orden, administrador). La elevación siempre pasa por el UAC de Windows.")}</span>
    </div>
    <label class="check">
        <input type="checkbox" data-testid="settings-external-control" bind:checked={draft.externalControl} />
        <span>
            <strong>{app.t("settings.externalControl", "Aceptar pestañas de otros programas en esta ventana")}</strong>
            <small>{app.t("settings.externalControlHint", "Apagado, cada petición abre su propia ventana.")}</small>
        </span>
    </label>
    <label class="field">
        <span>{app.t("settings.externalOpenTarget", "Lo que se abre desde fuera, sin decir dónde")}</span>
        <select data-testid="settings-external-open-target" bind:value={draft.externalOpenTarget} disabled={!draft.externalControl}>
            <option value="tab">{app.t("settings.externalOpenTargetTab", "Pestaña nueva en la ventana abierta")}</option>
            <option value="window">{app.t("settings.externalOpenTargetWindow", "Ventana nueva")}</option>
        </select>
    </label>

    <div class="heading">
        <strong>{app.t("settings.explorerExtras", "Explorador y buscador")}</strong>
    </div>
    <label class="check">
        <input type="checkbox" data-testid="settings-integration-admin-menu" checked={extras.adminMenu} disabled={busy !== null} onchange={(event) => setItem("admin-menu", event.currentTarget.checked)} />
        <span>
            <strong>{app.t("integration.verbAdmin", "Abrir WTerminal aquí como administrador")}</strong>
            <small>{app.t("settings.adminMenuHint", "En el menú de las carpetas, con el escudo: pide el UAC cada vez.")}</small>
        </span>
    </label>
    <label class="check">
        <input type="checkbox" data-testid="settings-integration-search" checked={extras.search} disabled={busy !== null} onchange={(event) => setItem("search", event.currentTarget.checked)} />
        <span>
            <strong>{app.t("settings.searchIntegration", "Escribir «terminal» en el buscador abre WTerminal")}</strong>
            <small>{app.t("settings.searchIntegrationHint", "Un acceso directo «WTerminal» en el menú Inicio (si la versión instalada no tiene ya el suyo) y terminal.exe en Win+R. Solo tu usuario.")}</small>
        </span>
    </label>

    <div class="heading">
        <strong>{app.t("settings.scriptAssociations", "Asociaciones de scripts")}</strong>
        <span>{app.t("settings.scriptAssociationsHint", "Ejecutar un script no es lo mismo que editarlo: cada verbo se enciende por separado. «Doble clic» hace que abrirlo lo ejecute en WTerminal.")}</span>
    </div>
    <table class="associations" data-testid="settings-integration-associations">
        <thead>
            <tr>
                <th></th>
                {#each ASSOCIATION_VERBS as verb (verb)}
                    <th>{verbLabel(verb)}</th>
                {/each}
            </tr>
        </thead>
        <tbody>
            {#each extras.associations as row (row.ext)}
                <tr data-ext={row.ext}>
                    <th scope="row"><code>.{row.ext}</code></th>
                    {#each ASSOCIATION_VERBS as verb (verb)}
                        {@const locked = associationLocked(row, verb)}
                        <td>
                            <input
                                type="checkbox"
                                data-testid={`settings-integration-assoc-${row.ext}-${verb}`}
                                aria-label={`.${row.ext} · ${verbLabel(verb)}`}
                                title={locked ? app.t("settings.assocLocked", "Elegiste otra aplicación en «Abrir con › Siempre»: Windows no deja cambiarla por programa.") : ""}
                                checked={associationChecked(row, verb)}
                                disabled={busy !== null || locked}
                                onchange={(event) => setItem(associationItem(row.ext, verb), event.currentTarget.checked)}
                            />
                        </td>
                    {/each}
                </tr>
            {/each}
        </tbody>
    </table>
    <label class="field">
        <span>{app.t("settings.associationEditor", "Orden de «Abrir con WTerminal» ({file} es la ruta; vacía: solo una pestaña en su carpeta)")}</span>
        <input type="text" data-testid="settings-association-editor" spellcheck="false" placeholder="edit {"{file}"}" bind:value={draft.associationEditor} />
    </label>
    {#if editorPreview}
        <div class="field-hint" data-testid="settings-association-editor-preview"><code>{editorPreview}</code></div>
    {/if}
    <label class="field">
        <span>{app.t("settings.scriptRunCommands", "Cómo ejecutar otras extensiones (una por línea: ext=orden {file})")}</span>
        <textarea rows="3" spellcheck="false" data-testid="settings-script-run-commands" placeholder="mysh=mysh {"{file}"}" bind:value={draft.scriptRunCommands}></textarea>
    </label>
    {#if runCommands.invalid.length > 0}
        <div class="field-hint warning" data-testid="settings-script-run-commands-invalid">
            {app.t("settings.scriptRunCommandsInvalid", "Se ignorarán: {lines}").replace("{lines}", runCommands.invalid.join(" · "))}
        </div>
    {/if}

    <div class="heading">
        <strong>{app.t("settings.defaultTerminal", "Terminal predeterminada de Windows")}</strong>
        <span>{app.t("settings.defaultTerminalHint", "Las consolas de Windows (cmd, PowerShell, un .bat o un programa de consola lanzado sin ventana) se abren en una pestaña de WTerminal. Los programas lanzados ocultos siguen igual.")}</span>
    </div>
    {#if handoff}
        {#if !handoff.supported}
            <div class="field-hint warning" data-testid="settings-integration-default-terminal-unsupported">{app.t("settings.defaultTerminalUnsupportedOs", "Necesita Windows 11 22H2 o posterior.")}</div>
        {:else if !handoff.available}
            <div class="field-hint warning" data-testid="settings-integration-default-terminal-missing">{app.t("settings.defaultTerminalMissing", "No disponible en esta copia de WTerminal: falta {files}.").replace("{files}", handoff.missing.join(", "))}</div>
        {:else}
            <label class="check">
                <input type="checkbox" data-testid="settings-integration-default-terminal-enabled" checked={handoff.enabled} disabled={busy !== null} onchange={(event) => setHandoff("default-terminal", event.currentTarget.checked)} />
                <span>
                    <strong>{app.t("settings.defaultTerminalHandoff", "Abrir las consolas de Windows en WTerminal")}</strong>
                    <small>{app.t("settings.defaultTerminalHandoffHint", "Solo tu usuario. Al quitarlo vuelve exactamente lo que había.")}</small>
                </span>
            </label>
            <label class="check">
                <input type="checkbox" data-testid="settings-integration-default-terminal-admin" checked={handoff.admin} disabled={busy !== null || (!handoff.enabled && !handoff.admin)} onchange={(event) => setHandoff("default-terminal-admin", event.currentTarget.checked)} />
                <span>
                    <strong>{app.t("settings.defaultTerminalAdmin", "También las consolas de administrador")}</strong>
                    <small>{app.t("settings.defaultTerminalAdminHint", "Pide el UAC. Van a una ventana de WTerminal de administrador, nunca a una sin elevar.")}</small>
                </span>
            </label>
            <label class="check">
                <input type="checkbox" data-testid="settings-integration-default-terminal-banner" checked={draft.handoffBanner} disabled={busy !== null || !draft.showSystemBanner} onchange={(event) => setHandoffBanner(event.currentTarget.checked)} />
                <span>
                    <strong>{app.t("settings.defaultTerminalBanner", "Banner de WTerminal en las shells traspasadas")}</strong>
                    <small>{app.t("settings.defaultTerminalBannerHint", "cmd, PowerShell, bash, zsh, fish, WSL, Nushell…: lo imprime la shell al arrancar, como en una pestaña normal.")}</small>
                    {#if handoff.enabled && handoff.bannerShells.length > 0}
                        <small data-testid="settings-integration-default-terminal-banner-shells">{app.t("settings.defaultTerminalBannerShells", "Ahora en: {shells}.").replace("{shells}", handoff.bannerShells.join(", "))}</small>
                    {/if}
                </span>
            </label>
        {/if}
        {#if handoff.windowsTerminal}
            <div class="field-hint warning" data-testid="settings-integration-default-terminal-wt">{app.t("settings.defaultTerminalWindowsTerminal", "Windows Terminal está instalado: Windows usa su OpenConsole, cuya versión decide Windows Terminal, y si eliges otra terminal en el ajuste de Windows, esto se desactiva. Funciona igual; sin Windows Terminal se usa el de WTerminal.")}</div>
        {/if}
        {#if handoff.otherCopy}
            <div class="field-hint" data-testid="settings-integration-default-terminal-other">{app.t("settings.defaultTerminalOtherCopy", "Lo tiene registrado otra copia de WTerminal: {path}.").replace("{path}", handoff.otherCopy)}</div>
        {/if}
    {/if}
    <div class="sub">
        <strong>{app.t("settings.defaultTerminalCurrent", "La terminal que usa Windows ahora")}</strong>
        <small>{app.t("settings.defaultTerminalCurrentHint", "La que abre las consolas nuevas. También se elige en Configuración › Sistema › Para programadores › Terminal: si eliges otra allí, lo de arriba se desactiva.")}</small>
    </div>
    <div class="field-hint" data-testid="settings-integration-default-terminal" data-choice={extras.defaultTerminal.choice}>
        {app.t("settings.defaultTerminalNow", "Ahora: {terminal}.").replace("{terminal}", app.t(terminalLabel[0], terminalLabel[1]))}
    </div>
    <div class="update-row">
        <button type="button" class="secondary" data-testid="settings-integration-default-terminal-open" onclick={openWindowsSetting}>{app.t("settings.defaultTerminalOpen", "Abrir el ajuste de Windows")}</button>
    </div>

    <div class="heading">
        <strong>{app.t("settings.windowsSudo", "Sudo de Windows")}</strong>
        <span>{app.t("settings.windowsSudoHint", "Lo que necesita administrador (acciones de Entorno y dependencias, «Actualizar todo con winget») se reintenta con gsudo o, si no hay, con el sudo de Windows en línea. Activarlo pide el UAC una vez.")}</span>
    </div>
    <div class="field-hint" data-testid="settings-integration-sudo" data-mode={sudo?.mode ?? ""} data-available={sudo ? String(sudo.available) : ""}>
        {sudoModeText}
    </div>
    {#if sudo?.available}
        <div class="update-row">
            {#if sudo.mode !== "normal"}
                <button type="button" class="secondary" data-testid="settings-integration-sudo-enable" disabled={busy !== null} onclick={enableSudo}>{app.t("settings.windowsSudoEnable", "Activar sudo en línea")}</button>
            {/if}
            {#if sudo.mode !== "disabled"}
                <button type="button" class="secondary" data-testid="settings-integration-sudo-disable" disabled={busy !== null} onclick={disableSudo}>{app.t("settings.windowsSudoDisable", "Desactivar sudo de Windows")}</button>
            {/if}
        </div>
    {/if}
    {#if message}
        <div class="field-hint" role="status">{message}</div>
    {/if}
</div>

<style>
    .windows-integration {
        display: flex;
        flex-direction: column;
        gap: 9px;
    }

    .heading {
        display: flex;
        flex-direction: column;
        gap: 2px;
    }

    .heading strong {
        font-size: 12px;
    }

    .heading span,
    .field-hint {
        color: var(--muted);
        font-size: 10px;
    }

    .field-hint.warning {
        color: var(--warning);
    }

    .check {
        display: flex;
        align-items: flex-start;
        gap: 8px;
        cursor: pointer;
    }

    .check span {
        display: flex;
        flex-direction: column;
    }

    .check strong {
        font-size: 11px;
    }

    .check small {
        color: var(--muted);
        font-size: 10px;
    }

    .sub {
        display: flex;
        flex-direction: column;
        gap: 2px;
        margin-top: 4px;
    }

    .sub strong {
        font-size: 11px;
    }

    .sub small {
        color: var(--muted);
        font-size: 10px;
    }

    .field {
        display: flex;
        min-width: 0;
        flex-direction: column;
        gap: 5px;
        color: var(--muted);
        font-size: 10px;
    }

    .field input,
    .field select,
    .field textarea {
        box-sizing: border-box;
        width: 100%;
        min-height: 32px;
        padding: 6px 8px;
        border: 1px solid var(--border);
        border-radius: 6px;
        background: var(--surface-alt);
        color: var(--text);
        font: inherit;
        font-size: 11px;
    }

    .field input:focus,
    .field select:focus,
    .field textarea:focus {
        border-color: var(--accent);
        outline: none;
        box-shadow: 0 0 0 2px var(--accent-soft);
    }

    .associations {
        border-collapse: collapse;
        font-size: 11px;
    }

    .associations th,
    .associations td {
        padding: 3px 8px;
        border-bottom: 1px solid var(--border);
        text-align: center;
    }

    .associations thead th {
        color: var(--muted);
        font-size: 10px;
        font-weight: 600;
    }

    .associations tbody th {
        text-align: left;
    }

    .update-row {
        display: flex;
        flex-wrap: wrap;
        gap: 8px;
    }

    .update-row button {
        padding: 5px 14px;
        border: 1px solid var(--border);
        border-radius: 4px;
        background: var(--surface-alt);
        color: var(--text);
        font: inherit;
        font-size: 11px;
        cursor: pointer;
    }
</style>
