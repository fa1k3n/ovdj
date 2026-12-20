*** Settings ***
Documentation     Starting and stopping RinkDJ for a suite: a fresh engine with the demo game, the desktop client, and a second controller.
Library           ../RinkDJ.py

*** Keywords ***
Start RinkDJ
    Start Engine
    Start Client
    Client Should Be Connected
    Connect Controller
    Text Should Be    sb-home-score    2

Stop RinkDJ
    Stop Everything

Screenshot If Failed
    Run Keyword If Test Failed    Take Screenshot    failure

Go To
    [Arguments]    ${view}
    # With an RCP server In-game is the RCP screen (#14): its nav leads to the other views
    ${rcp}=    Run Keyword And Return Status    Should Be Visible    rcp-ingame    timeout=0.3s
    IF    ${rcp} and '${view}' != 'in-game'    Click    rcp-nav-planning
    Click    nav-${view}
    IF    '${view}' == 'in-game' and ${rcp}
        Should Be Visible    rcp-ingame
    ELSE
        Should Be Visible    view-${view}
    END
