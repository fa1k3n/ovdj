*** Settings ***
Variables         names.py
Documentation     Starting and stopping OV DJ Desktop for a suite: a fresh OVCP server with its demo clips and the desktop client.
Library           ../OvdjDesktop.py

*** Keywords ***
Start OV DJ Desktop
    [Arguments]    @{server}
    Start OVCP Server    @{server}
    Start Client    --ovcp-terminal
    OVCP Should Be Connected
    Resize Window    1366    768
    Should Be Visible    ovcp-ingame

Stop OV DJ Desktop
    Stop Everything

Screenshot If Failed
    Run Keyword If Test Failed    Take Screenshot    failure

Go To
    [Arguments]    ${view}
    Click    ovcp-nav-${view}
    IF    '${view}' == 'in-game'
        Should Be Visible    ovcp-ingame
    ELSE
        Should Be Visible    view-${view}
    END

Go To Setup
    [Arguments]    ${tab}
    Go To    settings
    Click    setup-tab-${tab}
    Should Be Visible    setup-${tab}

Choose Language
    [Documentation]    In Setup › Look: a drop-down (#434). `default` is the computer's.
    [Arguments]    ${language}
    Click    language
    Click    language-${language}
    Should Not Be Visible    language-${language}

Add A Controller
    [Documentation]    Adds the first one of its kind (deck, midi, shuttle) that is plugged in and not added yet; its settings are open then.
    [Arguments]    ${kind}
    Go To Setup    controllers
    ${there}=    Visible Names    control-add
    IF    'control-add' in $there    Click    control-add
    Should Be Visible    control-found
    ${n}=    Found Controller    ${kind}
    Click    found-${n}-add
    Should Be Visible    control-open

Open Controller
    [Documentation]    Opens the settings of the n-th one in the list, if they are not open.
    [Arguments]    ${n}
    Go To Setup    controllers
    ${there}=    Visible Names    control-open
    IF    'control-open' not in $there    Click    control-${n}-name
    Should Be Visible    control-open
