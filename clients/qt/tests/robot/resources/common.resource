*** Settings ***
Documentation     Starting and stopping RinkDJ for a suite: a fresh RCP server with its demo clips and the desktop client.
Library           ../RinkDJ.py

*** Keywords ***
Start RinkDJ
    [Arguments]    @{server}
    Start RCP Server    @{server}
    Start Client    --rcp-terminal
    RCP Should Be Connected
    Resize Window    1366    768
    Should Be Visible    rcp-ingame

Stop RinkDJ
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
