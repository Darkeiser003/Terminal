<script lang="ts">
    // Integración con Windows: WTerminal como terminal del sistema. Abrir desde
    // otros programas (`wterminal open`), abrir aquí como administrador,
    // «terminal» en el buscador, las extensiones que ejecuta (cada verbo por
    // separado y por grupos), la terminal predeterminada y el sudo de Windows.
    // Lo del registro se aplica al momento y se lee de vuelta; lo demás son
    // preferencias del borrador de Ajustes. Las casillas que tocan el registro
    // llevan «integration» en su data-testid: la prueba de «todas las casillas»
    // no las toca.
    import { app } from "../lib/appState.svelte";
    import * as api from "../lib/api";
    import type { DefaultTerminalHandoff, Preferences, WindowsIntegrationStatus, WindowsSudoStatus } from "../lib/types";
    import {
        ASSOCIATION_VERBS,
        associationChecked,
        associationGroupItem,
        associationGroupLabel,
        associationItem,
        associationLocked,
        associationOpener,
        defaultTerminalLabel,
        groupAssociations,
        parseRunCommands,
        templatePreview,
        type AssociationVerb,
    } from "../lib/windows-integration";
    import type { ScriptAssociation } from "../lib/types";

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

    /** Aplica una casilla. Si Windows no lo admite, vuelve a como estaba. */
    async function setItem(item: string, box: HTMLInputElement): Promise<void> {
        if (busy) return;
        busy = item;
        message = "";
        const enabled = box.checked;
        try {
            onstatus(await api.setWindowsIntegrationItem(item, enabled));
            message = app.t("settings.windowsIntegrationUpdated", "Integración de Windows actualizada para el usuario actual.");
        } catch (error) {
            box.checked = !enabled;
            message = String(error);
        } finally {
            busy = null;
        }
    }

    // Las extensiones, por grupos plegados; al buscar se abren los que casan.
    let query = $state("");
    let opened = $state<Record<string, boolean>>({});
    let onlyActive = $state(false);
    // Con la lista recortada no se ve el grupo entero.
    const searching = $derived(query.trim() !== "" || onlyActive);
    const groups = $derived(groupAssociations(
        onlyActive ? extras.associations.filter((row) => ASSOCIATION_VERBS.some((verb) => associationChecked(row, verb))) : extras.associations,
        query,
        groupName,
    ));

    function groupName(group: string): string {
        const [key, text] = associationGroupLabel(group);
        return app.t(key, text);
    }

    function openerText(row: ScriptAssociation): string {
        const opener = associationOpener(row);
        return app.t("settings.assocOpener", "Doble clic: {opener}")
            .replace("{opener}", typeof opener === "string" ? opener : app.t(opener[0], opener[1]));
    }

    async function openDefaultApps(): Promise<void> {
        try {
            await api.openDefaultAppsSettings();
        } catch (error) {
            message = String(error);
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
        // Otra vez con cada cambio: el doble clic de .bat también la cambia.
        void status;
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
        <input type="checkbox" data-testid="settings-integration-menus" checked={status.contextMenuRegistered} disabled={busy !== null} onchange={(event) => setItem("menus", event.currentTarget)} />
        <span><strong>{app.t("settings.windowsContext", "Menú «Abrir WTerminal aquí» en las carpetas, App Paths y protocolo wterminal://")}</strong></span>
    </label>
    <label class="check">
        <input type="checkbox" data-testid="settings-integration-any-file" checked={extras.anyFile} disabled={busy !== null} onchange={(event) => setItem("any-file", event.currentTarget)} />
        <span>
            <strong>{app.t("integration.verbOpen", "Abrir con WTerminal")}</strong>
            <small>{app.t("settings.anyFileHint", "En el menú de cualquier archivo, menos los programas, los accesos directos y las extensiones de abajo.")}</small>
        </span>
    </label>
    <label class="check">
        <input type="checkbox" data-testid="settings-integration-admin-menu" checked={extras.adminMenu} disabled={busy !== null} onchange={(event) => setItem("admin-menu", event.currentTarget)} />
        <span>
            <strong>{app.t("integration.verbAdmin", "Abrir WTerminal aquí como administrador")}</strong>
            <small>{app.t("settings.adminMenuHint", "En el menú de las carpetas, con el escudo: pide el UAC cada vez.")}</small>
        </span>
    </label>
    <label class="check">
        <input type="checkbox" data-testid="settings-integration-search" checked={extras.search} disabled={busy !== null} onchange={(event) => setItem("search", event.currentTarget)} />
        <span>
            <strong>{app.t("settings.searchIntegration", "«WTerminal» en el menú Inicio y «terminal» en Win+R")}</strong>
            <small>{app.t("settings.searchIntegrationHint", "Un acceso directo «WTerminal» en el menú Inicio (si la versión instalada no tiene ya el suyo) y terminal.exe en Win+R. Solo tu usuario.")}</small>
        </span>
    </label>

    <div class="heading">
        <strong>{app.t("settings.scriptAssociations", "Extensiones de la terminal")}</strong>
        <span>{app.t("settings.scriptAssociationsHint", "Con «Ejecutar en WTerminal» sale en el menú del archivo y en «Abrir con». «Doble clic» lo propone para abrirlo: si el archivo ya tiene otra aplicación, Windows pregunta una vez y «Siempre» la cambia.")}</span>
    </div>
    <div class="association-tools">
        <input
            type="search"
            spellcheck="false"
            data-testid="settings-integration-assoc-search"
            placeholder={app.t("settings.assocSearch", "Buscar una extensión o un lenguaje")}
            aria-label={app.t("settings.assocSearch", "Buscar una extensión o un lenguaje")}
            bind:value={query}
        />
        <label class="only-active">
            <input type="checkbox" data-testid="settings-integration-assoc-active" bind:checked={onlyActive} />
            {app.t("settings.assocOnlyActive", "Solo las activadas")}
        </label>
        <button
            type="button"
            class="secondary"
            data-testid="settings-integration-default-apps"
            title={app.t("settings.assocDefaultAppsHint", "Abre la ficha de WTerminal en Aplicaciones predeterminadas.")}
            onclick={openDefaultApps}
        >{app.t("settings.assocDefaultApps", "Elegirlas en Windows")}</button>
    </div>
    <div class="association-groups" data-testid="settings-integration-associations">
        {#each groups as group (group.id)}
            <details
                data-testid={`settings-integration-assoc-group-${group.id}`}
                bind:open={() => searching || (opened[group.id] ?? false), (open) => { if (!searching) opened[group.id] = open; }}
            >
                <summary>
                    <span class="name">{app.t(group.label[0], group.label[1])}</span>
                    <span class="count">{group.active}/{group.rows.length}</span>
                    <span class="chevron" aria-hidden="true">›</span>
                </summary>
                <table class="associations">
                    <thead>
                        <tr>
                            <th></th>
                            {#each ASSOCIATION_VERBS as verb (verb)}
                                <th>{verbLabel(verb)}</th>
                            {/each}
                        </tr>
                    </thead>
                    <tbody>
                        <!-- Al buscar no se ve el grupo entero: no se ofrece cambiarlo. -->
                        {#if !searching}
                            <tr class="whole">
                                <th scope="row">{app.t("settings.assocGroupAll", "Todo el grupo")}</th>
                                {#each ASSOCIATION_VERBS as verb (verb)}
                                    <td>
                                        <input
                                            type="checkbox"
                                            data-testid={`settings-integration-assoc-group-${group.id}-${verb}`}
                                            aria-label={`${app.t(group.label[0], group.label[1])} · ${verbLabel(verb)}`}
                                            checked={group.state[verb] === "all"}
                                            indeterminate={group.state[verb] === "some"}
                                            disabled={busy !== null}
                                            onchange={(event) => setItem(associationGroupItem(group.id, verb), event.currentTarget)}
                                        />
                                    </td>
                                {/each}
                            </tr>
                        {/if}
                        {#each group.rows as row (row.ext)}
                            <tr data-ext={row.ext} data-opener={row.opener}>
                                <th scope="row">
                                    <span><code>.{row.ext}</code> {row.name}</span>
                                    <small>{openerText(row)}{#if row.missing}{" · "}<span class="missing">{app.t("settings.assocMissing", "falta {program}").replace("{program}", row.missing)}</span>{/if}</small>
                                    {#if row.console}<small>{app.t("settings.assocLocked", "Los abre Windows en una consola: su doble clic es el de la terminal predeterminada.")}</small>{/if}
                                </th>
                                {#each ASSOCIATION_VERBS as verb (verb)}
                                    {@const locked = associationLocked(row, verb)}
                                    <td>
                                        <input
                                            type="checkbox"
                                            data-testid={`settings-integration-assoc-${row.ext}-${verb}`}
                                            aria-label={`.${row.ext} · ${verbLabel(verb)}`}
                                            checked={associationChecked(row, verb)}
                                            disabled={busy !== null || locked}
                                            onchange={(event) => setItem(associationItem(row.ext, verb), event.currentTarget)}
                                        />
                                    </td>
                                {/each}
                            </tr>
                        {/each}
                    </tbody>
                </table>
            </details>
        {:else}
            <div class="field-hint">{app.t("settings.assocNone", "Ninguna extensión coincide.")}</div>
        {/each}
    </div>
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
                <input type="checkbox" data-testid="settings-integration-default-terminal-banner" bind:checked={draft.handoffBanner} disabled={!draft.showSystemBanner} />
                <span>
                    <strong>{app.t("settings.defaultTerminalBanner", "Banner de WTerminal en las shells traspasadas")}</strong>
                    <small>{app.t("settings.defaultTerminalBannerHint", "Se escribe antes de que empiece la shell: cmd, PowerShell, Git Bash, Nushell, WSL…")}</small>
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
        font-size: calc(12px * var(--letters, 1));
    }

    .heading span,
    .field-hint {
        color: var(--muted);
        font-size: calc(11px * var(--letters, 1));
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
        font-size: calc(11px * var(--letters, 1));
    }

    .check small {
        color: var(--muted);
        font-size: calc(11px * var(--letters, 1));
    }

    .sub {
        display: flex;
        flex-direction: column;
        gap: 2px;
        margin-top: 4px;
    }

    .sub strong {
        font-size: calc(11px * var(--letters, 1));
    }

    .sub small {
        color: var(--muted);
        font-size: calc(11px * var(--letters, 1));
    }

    .field {
        display: flex;
        min-width: 0;
        flex-direction: column;
        gap: 5px;
        color: var(--muted);
        font-size: calc(11px * var(--letters, 1));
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
        font-size: calc(11px * var(--letters, 1));
    }

    .field input:focus,
    .field select:focus,
    .field textarea:focus {
        border-color: var(--accent);
        outline: none;
        box-shadow: 0 0 0 2px var(--accent-soft);
    }

    .association-tools {
        display: flex;
        flex-wrap: wrap;
        gap: 8px;
    }

    .association-tools input {
        flex: 1 1 200px;
        box-sizing: border-box;
        min-height: 30px;
        padding: 5px 8px;
        border: 1px solid var(--border);
        border-radius: 6px;
        background: var(--surface-alt);
        color: var(--text);
        font: inherit;
        font-size: calc(11px * var(--letters, 1));
    }

    .association-groups {
        display: flex;
        flex-direction: column;
        gap: 6px;
    }

    details {
        border: 1px solid var(--border);
        border-radius: 6px;
        background: var(--surface-alt);
        overflow: hidden;
    }

    summary {
        display: flex;
        align-items: center;
        gap: 8px;
        padding: 7px 10px;
        cursor: pointer;
        list-style: none;
        user-select: none;
        font-size: calc(11px * var(--letters, 1));
    }

    summary::-webkit-details-marker {
        display: none;
    }

    summary:hover {
        background: var(--surface-hover);
    }

    summary .name {
        flex: 1;
        font-weight: 600;
    }

    .count,
    .chevron,
    .associations small {
        color: var(--muted);
        font-size: calc(11px * var(--letters, 1));
    }

    .chevron {
        transition: transform 0.15s ease;
    }

    details[open] .chevron {
        transform: rotate(90deg);
    }

    .associations {
        width: 100%;
        border-collapse: collapse;
        border-top: 1px solid var(--border);
        font-size: calc(11px * var(--letters, 1));
    }

    .associations th,
    .associations td {
        padding: 4px 8px;
        border-bottom: 1px solid var(--border);
        text-align: center;
    }

    .associations tr:last-child > * {
        border-bottom: 0;
    }

    .associations thead th {
        color: var(--muted);
        font-size: calc(11px * var(--letters, 1));
        font-weight: 600;
    }

    .associations tbody th {
        width: 100%;
        text-align: left;
        font-weight: 400;
    }

    .associations tbody th small {
        display: block;
    }

    .associations .missing {
        color: var(--warning);
    }

    .associations .whole {
        background: var(--surface);
    }

    .update-row {
        display: flex;
        flex-wrap: wrap;
        gap: 8px;
    }

    .only-active {
        display: flex;
        align-items: center;
        gap: 6px;
        font-size: calc(11px * var(--letters, 1));
        cursor: pointer;
    }

    .association-tools button,
    .update-row button {
        padding: 5px 14px;
        border: 1px solid var(--border);
        border-radius: 4px;
        background: var(--surface-alt);
        color: var(--text);
        font: inherit;
        font-size: calc(11px * var(--letters, 1));
        cursor: pointer;
    }
</style>
