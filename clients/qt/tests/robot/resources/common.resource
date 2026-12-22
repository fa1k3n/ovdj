*** Settings ***
Documentation     Starting and stopping Puckspin for a suite: a fresh RCP server with its demo clips and the desktop client.
Library           ../Puckspin.py

*** Keywords ***
Start Puckspin
    [Arguments]    @{server}
    Start RCP Server    @{server}
    Start Client    --rcp-terminal
    RCP Should Be Connected
    Resize Window    1366    768
    Should Be Visible    rcp-ingame

Stop Puckspin
    Stop Everything

Screenshot If Failed
    Run Keyword If Test Failed    Take Screenshot    failure

Go To
    [Arguments]    ${view}
    Click    rcp-nav-${view}
    IF    '${view}' == 'in-game'
        Should Be Visible    rcp-ingame
    ELSE
        Should Be Visible    view-${view}
    END

Go To Setup
    [Arguments]    ${tab}
    Go To    settings
    Click    setup-tab-${tab}
    Should Be Visible    setup-${tab}
