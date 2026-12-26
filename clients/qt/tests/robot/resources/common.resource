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

Start Again If Failed
    [Documentation]    The next test begins from a known state: what a failed one left is gone (#436).
    [Arguments]    ${start}=Start OV DJ Desktop
    Screenshot If Failed
    IF    '${TEST STATUS}' == 'FAIL'
        Run Keyword And Ignore Error    Stop Everything
        Run Keyword    ${start}
    END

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
