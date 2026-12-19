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
    Click    nav-${view}
    Should Be Visible    view-${view}
