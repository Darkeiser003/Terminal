; Generado por scripts/installer-strings.mjs desde default_settings.toml. No editar.
!macro WT_SETTINGS OPEN DO CHOICE CLOSE
  !insertmacro ${OPEN} personalization "$(wtTab_personalization)" "$(wtTabHint_personalization)"
  !insertmacro ${CHOICE} language "$(wtSet_language)" "$(wtHint_language)"
  !insertmacro ${CHOICE} themeId "$(wtSet_themeId)" "$(wtHint_themeId)"
  !insertmacro ${DO} "/o" themeRecolorAll "$(wtSet_themeRecolorAll)" "$(wtHint_themeRecolorAll)"
  !insertmacro ${DO} "/o" themeHighContrast "$(wtSet_themeHighContrast)" "$(wtHint_themeHighContrast)"
  !insertmacro ${CHOICE} terminalContrast "$(wtSet_terminalContrast)" "$(wtHint_terminalContrast)"
  !insertmacro ${DO} "" systemContrast "$(wtSet_systemContrast)" "$(wtHint_systemContrast)"
  !insertmacro ${CHOICE} screenReader "$(wtSet_screenReader)" "$(wtHint_screenReader)"
  !insertmacro ${CHOICE} uiDensity "$(wtSet_uiDensity)" "$(wtHint_uiDensity)"
  !insertmacro ${CHOICE} uiFontFamily "$(wtSet_uiFontFamily)" "$(wtHint_uiFontFamily)"
  !insertmacro ${DO} "" showTabBar "$(wtSet_showTabBar)" "$(wtHint_showTabBar)"
  !insertmacro ${DO} "" showEnvironmentSelector "$(wtSet_showEnvironmentSelector)" "$(wtHint_showEnvironmentSelector)"
  !insertmacro ${DO} "" showRefreshButton "$(wtSet_showRefreshButton)" "$(wtHint_showRefreshButton)"
  !insertmacro ${DO} "" showLanguageButton "$(wtSet_showLanguageButton)" "$(wtHint_showLanguageButton)"
  !insertmacro ${DO} "" showAgentChatButton "$(wtSet_showAgentChatButton)" "$(wtHint_showAgentChatButton)"
  !insertmacro ${DO} "" showDependenciesPanel "$(wtSet_showDependenciesPanel)" "$(wtHint_showDependenciesPanel)"
  !insertmacro ${DO} "" showProjectsPanel "$(wtSet_showProjectsPanel)" "$(wtHint_showProjectsPanel)"
  !insertmacro ${DO} "" showScriptsPanel "$(wtSet_showScriptsPanel)" "$(wtHint_showScriptsPanel)"
  !insertmacro ${DO} "" showExplorerPanel "$(wtSet_showExplorerPanel)" "$(wtHint_showExplorerPanel)"
  !insertmacro ${DO} "" exclusiveAccordionGroups "$(wtSet_exclusiveAccordionGroups)" "$(wtHint_exclusiveAccordionGroups)"
  !insertmacro ${DO} "/o" autoOpenFirstGroup "$(wtSet_autoOpenFirstGroup)" "$(wtHint_autoOpenFirstGroup)"
  !insertmacro ${DO} "/o" terminalOnlyMode "$(wtSet_terminalOnlyMode)" "$(wtHint_terminalOnlyMode)"
  !insertmacro ${DO} "" showTerminalOnlyGuide "$(wtSet_showTerminalOnlyGuide)" "$(wtHint_showTerminalOnlyGuide)"
  !insertmacro ${CHOICE} terminalRightClick "$(wtSet_terminalRightClick)" "$(wtHint_terminalRightClick)"
  !insertmacro ${CLOSE}
  !insertmacro ${OPEN} terminal "$(wtTab_terminal)" "$(wtTabHint_terminal)"
  !insertmacro ${CHOICE} terminalFontFamily "$(wtSet_terminalFontFamily)" "$(wtHint_terminalFontFamily)"
  !insertmacro ${CHOICE} terminalFontWeight "$(wtSet_terminalFontWeight)" "$(wtHint_terminalFontWeight)"
  !insertmacro ${CHOICE} terminalCursorStyle "$(wtSet_terminalCursorStyle)" "$(wtHint_terminalCursorStyle)"
  !insertmacro ${DO} "" terminalCursorBlink "$(wtSet_terminalCursorBlink)" "$(wtHint_terminalCursorBlink)"
  !insertmacro ${DO} "" copyOnSelect "$(wtSet_copyOnSelect)" "$(wtHint_copyOnSelect)"
  !insertmacro ${DO} "" pasteWarning "$(wtSet_pasteWarning)" "$(wtHint_pasteWarning)"
  !insertmacro ${DO} "" pasteWarningHeld "$(wtSet_pasteWarningHeld)" "$(wtHint_pasteWarningHeld)"
  !insertmacro ${DO} "" closeWarning "$(wtSet_closeWarning)" "$(wtHint_closeWarning)"
  !insertmacro ${DO} "" restoreTabs "$(wtSet_restoreTabs)" "$(wtHint_restoreTabs)"
  !insertmacro ${DO} "" terminalCommandMarks "$(wtSet_terminalCommandMarks)" "$(wtHint_terminalCommandMarks)"
  !insertmacro ${DO} "" terminalLinks "$(wtSet_terminalLinks)" "$(wtHint_terminalLinks)"
  !insertmacro ${DO} "" terminalLinksConfirm "$(wtSet_terminalLinksConfirm)" "$(wtHint_terminalLinksConfirm)"
  !insertmacro ${DO} "" pythonReplVisibleWidth "$(wtSet_pythonReplVisibleWidth)" "$(wtHint_pythonReplVisibleWidth)"
  !insertmacro ${DO} "/o" keepActionCommandLine "$(wtSet_keepActionCommandLine)" "$(wtHint_keepActionCommandLine)"
  !insertmacro ${DO} "" actionCommandsAtOnce "$(wtSet_actionCommandsAtOnce)" "$(wtHint_actionCommandsAtOnce)"
  !insertmacro ${DO} "" suggestMissingTools "$(wtSet_suggestMissingTools)" "$(wtHint_suggestMissingTools)"
  !insertmacro ${DO} "" busyTabRename "$(wtSet_busyTabRename)" "$(wtHint_busyTabRename)"
  !insertmacro ${DO} "" busyTabColor "$(wtSet_busyTabColor)" "$(wtHint_busyTabColor)"
  !insertmacro ${DO} "" commandDoneNotice "$(wtSet_commandDoneNotice)" "$(wtHint_commandDoneNotice)"
  !insertmacro ${DO} "" commandDoneOtherTab "$(wtSet_commandDoneOtherTab)" "$(wtHint_commandDoneOtherTab)"
  !insertmacro ${DO} "/o" busyTabGroup "$(wtSet_busyTabGroup)" "$(wtHint_busyTabGroup)"
  !insertmacro ${DO} "" busyTabUngroup "$(wtSet_busyTabUngroup)" "$(wtHint_busyTabUngroup)"
  !insertmacro ${DO} "" shellAssist "$(wtSet_shellAssist)" "$(wtHint_shellAssist)"
  !insertmacro ${DO} "" offerShellAssist "$(wtSet_offerShellAssist)" "$(wtHint_offerShellAssist)"
  !insertmacro ${DO} "" shellAssistCmd "cmd · Clink" "$(wtHint_shellAssistCmd)"
  !insertmacro ${DO} "" shellAssistPowershell "PowerShell · PSReadLine" "$(wtHint_shellAssistPowershell)"
  !insertmacro ${DO} "" shellAssistBash "bash · ble.sh (WSL)" "$(wtHint_shellAssistBash)"
  !insertmacro ${DO} "" shellAssistZsh "zsh (WSL)" "$(wtHint_shellAssistZsh)"
  !insertmacro ${DO} "/o" shellAssistSuggestionItalic "$(wtSet_shellAssistSuggestionItalic)" "$(wtHint_shellAssistSuggestionItalic)"
  !insertmacro ${DO} "" shellAssistSyntax "$(wtSet_shellAssistSyntax)" "$(wtHint_shellAssistSyntax)"
  !insertmacro ${DO} "" shellAssistListView "$(wtSet_shellAssistListView)" "$(wtHint_shellAssistListView)"
  !insertmacro ${DO} "" showSystemBanner "$(wtSet_showSystemBanner)" "$(wtHint_showSystemBanner)"
  !insertmacro ${DO} "" bannerImage "$(wtSet_bannerImage)" "$(wtHint_bannerImage)"
  !insertmacro ${DO} "" clearReprintBanner "$(wtSet_clearReprintBanner)" "$(wtHint_clearReprintBanner)"
  !insertmacro ${CLOSE}
  !insertmacro ${OPEN} aiTab "$(wtTab_aiTab)" "$(wtTabHint_aiTab)"
  !insertmacro ${DO} "" aiKeyOffer "$(wtSet_aiKeyOffer)" "$(wtHint_aiKeyOffer)"
  !insertmacro ${DO} "" agentChat "$(wtSet_agentChat)" "$(wtHint_agentChat)"
  !insertmacro ${DO} "" agentChatRemember "$(wtSet_agentChatRemember)" "$(wtHint_agentChatRemember)"
  !insertmacro ${DO} "" agentChatHistory "$(wtSet_agentChatHistory)" "$(wtHint_agentChatHistory)"
  !insertmacro ${DO} "" agentChatRestore "$(wtSet_agentChatRestore)" "$(wtHint_agentChatRestore)"
  !insertmacro ${DO} "" agentChatNativeSessions "$(wtSet_agentChatNativeSessions)" "$(wtHint_agentChatNativeSessions)"
  !insertmacro ${DO} "" agentChatShowResumed "$(wtSet_agentChatShowResumed)" "$(wtHint_agentChatShowResumed)"
  !insertmacro ${DO} "/o" agentChatForgetNative "$(wtSet_agentChatForgetNative)" "$(wtHint_agentChatForgetNative)"
  !insertmacro ${DO} "/o" agentChatAutoTitle "$(wtSet_agentChatAutoTitle)" "$(wtHint_agentChatAutoTitle)"
  !insertmacro ${DO} "/o" agentChatCleanup "$(wtSet_agentChatCleanup)" "$(wtHint_agentChatCleanup)"
  !insertmacro ${DO} "" agentChatAdvisor "$(wtSet_agentChatAdvisor)" "$(wtHint_agentChatAdvisor)"
  !insertmacro ${DO} "/o" agentChatAdvisorSend "$(wtSet_agentChatAdvisorSend)" "$(wtHint_agentChatAdvisorSend)"
  !insertmacro ${DO} "" agentChatPinHelp "$(wtSet_agentChatPinHelp)" "$(wtHint_agentChatPinHelp)"
  !insertmacro ${DO} "/o" agentChatCanEdit "$(wtSet_agentChatCanEdit)" "$(wtHint_agentChatCanEdit)"
  !insertmacro ${DO} "/o" agentChatAllowBypass "$(wtSet_agentChatAllowBypass)" "$(wtHint_agentChatAllowBypass)"
  !insertmacro ${DO} "" agentChatGuide "$(wtSet_agentChatGuide)" "$(wtHint_agentChatGuide)"
  !insertmacro ${DO} "" agentTabGuide "$(wtSet_agentTabGuide)" "$(wtHint_agentTabGuide)"
  !insertmacro ${CHOICE} agentGuideLanguage "$(wtSet_agentGuideLanguage)" "$(wtHint_agentGuideLanguage)"
  !insertmacro ${DO} "" agentControl "$(wtSet_agentControl)" "$(wtHint_agentControl)"
  !insertmacro ${CLOSE}
  !insertmacro ${OPEN} environmentsTab "$(wtTab_environmentsTab)" "$(wtTabHint_environmentsTab)"
  !insertmacro ${DO} "/o" autoStartDocker "$(wtSet_autoStartDocker)" "$(wtHint_autoStartDocker)"
  !insertmacro ${DO} "" probeLowPriority "$(wtSet_probeLowPriority)" "$(wtHint_probeLowPriority)"
  !insertmacro ${DO} "" autoDetectAfterInstall "$(wtSet_autoDetectAfterInstall)" "$(wtHint_autoDetectAfterInstall)"
  !insertmacro ${DO} "" checkWslVirtualization "$(wtSet_checkWslVirtualization)" "$(wtHint_checkWslVirtualization)"
  !insertmacro ${DO} "" applyProgramDefaults "$(wtSet_applyProgramDefaults)" "$(wtHint_applyProgramDefaults)"
  !insertmacro ${CLOSE}
  !insertmacro ${OPEN} store "$(wtTab_store)" "$(wtTabHint_store)"
  !insertmacro ${DO} "" toolchainStoreEnabled "$(wtSet_toolchainStoreEnabled)" "$(wtHint_toolchainStoreEnabled)"
  !insertmacro ${DO} "" toolchainStoreDownloads "$(wtSet_toolchainStoreDownloads)" "$(wtHint_toolchainStoreDownloads)"
  !insertmacro ${DO} "" toolchainStoreAiModels "$(wtSet_toolchainStoreAiModels)" "$(wtHint_toolchainStoreAiModels)"
  !insertmacro ${DO} "" toolchainStoreTools "$(wtSet_toolchainStoreTools)" "$(wtHint_toolchainStoreTools)"
  !insertmacro ${DO} "" toolchainStoreReplHistory "$(wtSet_toolchainStoreReplHistory)" "$(wtHint_toolchainStoreReplHistory)"
  !insertmacro ${DO} "" toolchainStoreToolchains "$(wtSet_toolchainStoreToolchains)" "$(wtHint_toolchainStoreToolchains)"
  !insertmacro ${DO} "" toolchainStorePrograms "$(wtSet_toolchainStorePrograms)" "$(wtHint_toolchainStorePrograms)"
  !insertmacro ${DO} "/o" toolchainStoreProjects "$(wtSet_toolchainStoreProjects)" "$(wtHint_toolchainStoreProjects)"
  !insertmacro ${DO} "" toolchainStoreConfig "$(wtSet_toolchainStoreConfig)" "$(wtHint_toolchainStoreConfig)"
  !insertmacro ${DO} "" toolchainStorePlugins "$(wtSet_toolchainStorePlugins)" "$(wtHint_toolchainStorePlugins)"
  !insertmacro ${DO} "/o" regenerableAutoClean "$(wtSet_regenerableAutoClean)" "$(wtHint_regenerableAutoClean)"
  !insertmacro ${DO} "" regenerableCleanCaches "$(wtSet_regenerableCleanCaches)" "$(wtHint_regenerableCleanCaches)"
  !insertmacro ${DO} "" regenerableCleanDownloads "$(wtSet_regenerableCleanDownloads)" "$(wtHint_regenerableCleanDownloads)"
  !insertmacro ${DO} "" regenerableCleanDetection "$(wtSet_regenerableCleanDetection)" "$(wtHint_regenerableCleanDetection)"
  !insertmacro ${DO} "" regenerableCleanLogs "$(wtSet_regenerableCleanLogs)" "$(wtHint_regenerableCleanLogs)"
  !insertmacro ${CLOSE}
  !insertmacro ${OPEN} application "$(wtTab_application)" "$(wtTabHint_application)"
  !insertmacro ${DO} "/o" startMaximized "$(wtSet_startMaximized)" "$(wtHint_startMaximized)"
  !insertmacro ${DO} "" showFirstSteps "$(wtSet_showFirstSteps)" "$(wtHint_showFirstSteps)"
  !insertmacro ${DO} "/o" lowPowerMode "$(wtSet_lowPowerMode)" "$(wtHint_lowPowerMode)"
  !insertmacro ${DO} "" lowPowerSuggest "$(wtSet_lowPowerSuggest)" "$(wtHint_lowPowerSuggest)"
  !insertmacro ${DO} "" suggestRepositoryImport "$(wtSet_suggestRepositoryImport)" "$(wtHint_suggestRepositoryImport)"
  !insertmacro ${CHOICE} githubSessionMode "$(wtSet_githubSessionMode)" "$(wtHint_githubSessionMode)"
  !insertmacro ${DO} "" checkUpdatesOnStartup "$(wtSet_checkUpdatesOnStartup)" "$(wtHint_checkUpdatesOnStartup)"
  !insertmacro ${DO} "" checkProjectUpdatesOnStartup "$(wtSet_checkProjectUpdatesOnStartup)" "$(wtHint_checkProjectUpdatesOnStartup)"
  !insertmacro ${DO} "" checkPackageUpdatesOnStartup "$(wtSet_checkPackageUpdatesOnStartup)" "$(wtHint_checkPackageUpdatesOnStartup)"
  !insertmacro ${DO} "" updateReinstall "$(wtSet_updateReinstall)" "$(wtHint_updateReinstall)"
  !insertmacro ${CLOSE}
  !insertmacro ${OPEN} integration "$(wtTab_integration)" "$(wtTabHint_integration)"
  !insertmacro ${DO} "" externalControl "$(wtSet_externalControl)" "$(wtHint_externalControl)"
  !insertmacro ${CHOICE} externalOpenTarget "$(wtSet_externalOpenTarget)" "$(wtHint_externalOpenTarget)"
  !insertmacro ${DO} "" handoffBanner "$(wtSet_handoffBanner)" "$(wtHint_handoffBanner)"
  !insertmacro ${DO} "" offerGsudo "$(wtSet_offerGsudo)" "$(wtHint_offerGsudo)"
  !insertmacro ${CHOICE} webview2Missing "$(wtSet_webview2Missing)" "$(wtHint_webview2Missing)"
  !insertmacro ${DO} "/o" ltoolsEnabled "$(wtSet_ltoolsEnabled)" "$(wtHint_ltoolsEnabled)"
  !insertmacro ${CLOSE}
  !insertmacro ${OPEN} profilesTab "$(wtTab_profilesTab)" "$(wtTabHint_profilesTab)"
  !insertmacro ${DO} "" offerPortableProfile "$(wtSet_offerPortableProfile)" "$(wtHint_offerPortableProfile)"
  !insertmacro ${DO} "" offerProfileUpdate "$(wtSet_offerProfileUpdate)" "$(wtHint_offerProfileUpdate)"
  !insertmacro ${DO} "" profileAutoSave "$(wtSet_profileAutoSave)" "$(wtHint_profileAutoSave)"
  !insertmacro ${CLOSE}
!macroend
!macro WT_CHOICES DO
  !insertmacro ${DO} language
  !insertmacro ${DO} themeId
  !insertmacro ${DO} terminalContrast
  !insertmacro ${DO} screenReader
  !insertmacro ${DO} uiDensity
  !insertmacro ${DO} uiFontFamily
  !insertmacro ${DO} terminalRightClick
  !insertmacro ${DO} terminalFontFamily
  !insertmacro ${DO} terminalFontWeight
  !insertmacro ${DO} terminalCursorStyle
  !insertmacro ${DO} agentGuideLanguage
  !insertmacro ${DO} githubSessionMode
  !insertmacro ${DO} externalOpenTarget
  !insertmacro ${DO} webview2Missing
!macroend
!macro WT_OPTIONS_language DO
  !insertmacro ${DO} "" language auto "$(wtOpt_language_auto)" "$(wtHint_language)"
  !insertmacro ${DO} "/o" language en "English" "$(wtHint_language)"
  !insertmacro ${DO} "/o" language es "Español" "$(wtHint_language)"
  !insertmacro ${DO} "/o" language fr "Français" "$(wtHint_language)"
  !insertmacro ${DO} "/o" language de "Deutsch" "$(wtHint_language)"
  !insertmacro ${DO} "/o" language it "Italiano" "$(wtHint_language)"
  !insertmacro ${DO} "/o" language pt "Português" "$(wtHint_language)"
  !insertmacro ${DO} "/o" language ru "Русский" "$(wtHint_language)"
  !insertmacro ${DO} "/o" language zh "中文" "$(wtHint_language)"
  !insertmacro ${DO} "/o" language ja "日本語" "$(wtHint_language)"
  !insertmacro ${DO} "/o" language ko "한국어" "$(wtHint_language)"
  !insertmacro ${DO} "/o" language uk "Українська" "$(wtHint_language)"
  !insertmacro ${DO} "/o" language pl "Polski" "$(wtHint_language)"
  !insertmacro ${DO} "/o" language ro "Română" "$(wtHint_language)"
  !insertmacro ${DO} "/o" language ar "العربية" "$(wtHint_language)"
  !insertmacro ${DO} "/o" language hi "हिन्दी" "$(wtHint_language)"
!macroend
!macro WT_OPTIONS_themeId DO
  !insertmacro ${DO} "" themeId silver "$(wtOpt_themeId_silver)" "$(wtHint_themeId_silver)"
  !insertmacro ${DO} "/o" themeId slate "$(wtOpt_themeId_slate)" "$(wtHint_themeId_slate)"
  !insertmacro ${DO} "/o" themeId winslim "$(wtOpt_themeId_winslim)" "$(wtHint_themeId_winslim)"
  !insertmacro ${DO} "/o" themeId ocean "$(wtOpt_themeId_ocean)" "$(wtHint_themeId_ocean)"
  !insertmacro ${DO} "/o" themeId nordic "$(wtOpt_themeId_nordic)" "$(wtHint_themeId_nordic)"
  !insertmacro ${DO} "/o" themeId teal "$(wtOpt_themeId_teal)" "$(wtHint_themeId_teal)"
  !insertmacro ${DO} "/o" themeId mint "$(wtOpt_themeId_mint)" "$(wtHint_themeId_mint)"
  !insertmacro ${DO} "/o" themeId forest "$(wtOpt_themeId_forest)" "$(wtHint_themeId_forest)"
  !insertmacro ${DO} "/o" themeId matrix "$(wtOpt_themeId_matrix)" "$(wtHint_themeId_matrix)"
  !insertmacro ${DO} "/o" themeId amber "$(wtOpt_themeId_amber)" "$(wtHint_themeId_amber)"
  !insertmacro ${DO} "/o" themeId gold "$(wtOpt_themeId_gold)" "$(wtHint_themeId_gold)"
  !insertmacro ${DO} "/o" themeId crimson "$(wtOpt_themeId_crimson)" "$(wtHint_themeId_crimson)"
  !insertmacro ${DO} "/o" themeId ruby "$(wtOpt_themeId_ruby)" "$(wtHint_themeId_ruby)"
  !insertmacro ${DO} "/o" themeId violet "$(wtOpt_themeId_violet)" "$(wtHint_themeId_violet)"
  !insertmacro ${DO} "/o" themeId plum "$(wtOpt_themeId_plum)" "$(wtHint_themeId_plum)"
!macroend
!macro WT_OPTIONS_terminalContrast DO
  !insertmacro ${DO} "/o" terminalContrast off "$(wtOpt_terminalContrast_off)" "$(wtHint_terminalContrast)"
  !insertmacro ${DO} "" terminalContrast aa "$(wtOpt_terminalContrast_aa)" "$(wtHint_terminalContrast)"
  !insertmacro ${DO} "/o" terminalContrast aaa "$(wtOpt_terminalContrast_aaa)" "$(wtHint_terminalContrast)"
!macroend
!macro WT_OPTIONS_screenReader DO
  !insertmacro ${DO} "" screenReader auto "$(wtOpt_screenReader_auto)" "$(wtHint_screenReader)"
  !insertmacro ${DO} "/o" screenReader on "$(wtOpt_screenReader_on)" "$(wtHint_screenReader)"
  !insertmacro ${DO} "/o" screenReader off "$(wtOpt_screenReader_off)" "$(wtHint_screenReader)"
!macroend
!macro WT_OPTIONS_uiDensity DO
  !insertmacro ${DO} "" uiDensity comfortable "$(wtOpt_uiDensity_comfortable)" "$(wtHint_uiDensity)"
  !insertmacro ${DO} "/o" uiDensity compact "$(wtOpt_uiDensity_compact)" "$(wtHint_uiDensity)"
!macroend
!macro WT_OPTIONS_uiFontFamily DO
  !insertmacro ${DO} "" uiFontFamily terminal "$(wtOpt_uiFontFamily_terminal)" "$(wtHint_uiFontFamily)"
  !insertmacro ${DO} "/o" uiFontFamily system "$(wtOpt_uiFontFamily_system)" "$(wtHint_uiFontFamily)"
!macroend
!macro WT_OPTIONS_terminalRightClick DO
  !insertmacro ${DO} "" terminalRightClick menu "$(wtOpt_terminalRightClick_menu)" "$(wtHint_terminalRightClick)"
  !insertmacro ${DO} "/o" terminalRightClick paste "$(wtOpt_terminalRightClick_paste)" "$(wtHint_terminalRightClick)"
  !insertmacro ${DO} "/o" terminalRightClick copyPaste "$(wtOpt_terminalRightClick_copyPaste)" "$(wtHint_terminalRightClick)"
!macroend
!macro WT_OPTIONS_terminalFontFamily DO
  !insertmacro ${DO} "" terminalFontFamily ubuntu-mono "Ubuntu Mono" "$(wtHint_terminalFontFamily)"
  !insertmacro ${DO} "/o" terminalFontFamily system-mono "Cascadia / Consolas" "$(wtHint_terminalFontFamily)"
  !insertmacro ${DO} "/o" terminalFontFamily jetbrains "JetBrains Mono" "$(wtHint_terminalFontFamily)"
  !insertmacro ${DO} "/o" terminalFontFamily fira "Fira Code" "$(wtHint_terminalFontFamily)"
  !insertmacro ${DO} "/o" terminalFontFamily hack "Hack" "$(wtHint_terminalFontFamily)"
  !insertmacro ${DO} "/o" terminalFontFamily source-code-pro "Source Code Pro" "$(wtHint_terminalFontFamily)"
  !insertmacro ${DO} "/o" terminalFontFamily ibm-plex-mono "IBM Plex Mono" "$(wtHint_terminalFontFamily)"
  !insertmacro ${DO} "/o" terminalFontFamily iosevka "Iosevka" "$(wtHint_terminalFontFamily)"
  !insertmacro ${DO} "/o" terminalFontFamily victor-mono "Victor Mono" "$(wtHint_terminalFontFamily)"
  !insertmacro ${DO} "/o" terminalFontFamily inconsolata "Inconsolata" "$(wtHint_terminalFontFamily)"
  !insertmacro ${DO} "/o" terminalFontFamily monaspace "Monaspace Neon" "$(wtHint_terminalFontFamily)"
!macroend
!macro WT_OPTIONS_terminalFontWeight DO
  !insertmacro ${DO} "/o" terminalFontWeight light "$(wtOpt_terminalFontWeight_light)" "$(wtHint_terminalFontWeight)"
  !insertmacro ${DO} "" terminalFontWeight normal "$(wtOpt_terminalFontWeight_normal)" "$(wtHint_terminalFontWeight)"
  !insertmacro ${DO} "/o" terminalFontWeight medium "$(wtOpt_terminalFontWeight_medium)" "$(wtHint_terminalFontWeight)"
  !insertmacro ${DO} "/o" terminalFontWeight semibold "$(wtOpt_terminalFontWeight_semibold)" "$(wtHint_terminalFontWeight)"
  !insertmacro ${DO} "/o" terminalFontWeight bold "$(wtOpt_terminalFontWeight_bold)" "$(wtHint_terminalFontWeight)"
!macroend
!macro WT_OPTIONS_terminalCursorStyle DO
  !insertmacro ${DO} "" terminalCursorStyle block "$(wtOpt_terminalCursorStyle_block)" "$(wtHint_terminalCursorStyle)"
  !insertmacro ${DO} "/o" terminalCursorStyle bar "$(wtOpt_terminalCursorStyle_bar)" "$(wtHint_terminalCursorStyle)"
  !insertmacro ${DO} "/o" terminalCursorStyle underline "$(wtOpt_terminalCursorStyle_underline)" "$(wtHint_terminalCursorStyle)"
  !insertmacro ${DO} "/o" terminalCursorStyle beam "$(wtOpt_terminalCursorStyle_beam)" "$(wtHint_terminalCursorStyle)"
  !insertmacro ${DO} "/o" terminalCursorStyle underline-thick "$(wtOpt_terminalCursorStyle_underline_thick)" "$(wtHint_terminalCursorStyle)"
!macroend
!macro WT_OPTIONS_agentGuideLanguage DO
  !insertmacro ${DO} "" agentGuideLanguage en "$(wtOpt_agentGuideLanguage_en)" "$(wtHint_agentGuideLanguage)"
  !insertmacro ${DO} "/o" agentGuideLanguage es "$(wtOpt_agentGuideLanguage_es)" "$(wtHint_agentGuideLanguage)"
  !insertmacro ${DO} "/o" agentGuideLanguage auto "$(wtOpt_agentGuideLanguage_auto)" "$(wtHint_agentGuideLanguage)"
!macroend
!macro WT_OPTIONS_githubSessionMode DO
  !insertmacro ${DO} "" githubSessionMode onExhausted "$(wtOpt_githubSessionMode_onExhausted)" "$(wtHint_githubSessionMode)"
  !insertmacro ${DO} "/o" githubSessionMode always "$(wtOpt_githubSessionMode_always)" "$(wtHint_githubSessionMode)"
  !insertmacro ${DO} "/o" githubSessionMode never "$(wtOpt_githubSessionMode_never)" "$(wtHint_githubSessionMode)"
!macroend
!macro WT_OPTIONS_externalOpenTarget DO
  !insertmacro ${DO} "" externalOpenTarget tab "$(wtOpt_externalOpenTarget_tab)" "$(wtHint_externalOpenTarget)"
  !insertmacro ${DO} "/o" externalOpenTarget window "$(wtOpt_externalOpenTarget_window)" "$(wtHint_externalOpenTarget)"
!macroend
!macro WT_OPTIONS_webview2Missing DO
  !insertmacro ${DO} "" webview2Missing ask "$(wtOpt_webview2Missing_ask)" "$(wtHint_webview2Missing)"
  !insertmacro ${DO} "/o" webview2Missing download "$(wtOpt_webview2Missing_download)" "$(wtHint_webview2Missing)"
  !insertmacro ${DO} "/o" webview2Missing never "$(wtOpt_webview2Missing_never)" "$(wtHint_webview2Missing)"
!macroend
