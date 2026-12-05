on run {daemon_file, agent_file, user}

  set prefs_dir to "/Users/" & user & "/Library/Preferences/io.github.anhle9x.@App@/"
  set prefs_toml to quoted form of (prefs_dir & "@App@.toml")
  set prefs2_toml to quoted form of (prefs_dir & "@App@2.toml")

  set sh1 to "echo " & quoted form of daemon_file & " > /Library/LaunchDaemons/io.github.anhle9x.@App@_service.plist && chown root:wheel /Library/LaunchDaemons/io.github.anhle9x.@App@_service.plist;"

  set sh2 to "echo " & quoted form of agent_file & " > /Library/LaunchAgents/io.github.anhle9x.@App@_server.plist && chown root:wheel /Library/LaunchAgents/io.github.anhle9x.@App@_server.plist;"

  set sh3 to "cp -rf " & prefs_toml & " /var/root/Library/Preferences/io.github.anhle9x.@App@/;"

  set sh4 to "cp -rf " & prefs2_toml & " /var/root/Library/Preferences/io.github.anhle9x.@App@/;"

  set sh5 to "launchctl bootout system/io.github.anhle9x.@App@_service 2>/dev/null || launchctl unload -w /Library/LaunchDaemons/io.github.anhle9x.@App@_service.plist 2>/dev/null || true; launchctl bootstrap system /Library/LaunchDaemons/io.github.anhle9x.@App@_service.plist 2>/dev/null || launchctl load -w /Library/LaunchDaemons/io.github.anhle9x.@App@_service.plist;"

  set sh to sh1 & sh2 & sh3 & sh4 & sh5

  do shell script sh with prompt "@App@ wants to install daemon and agent" with administrator privileges
end run
