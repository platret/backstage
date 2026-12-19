#if DEBUG
  extension PreviewStates {
    /// Your files: the home folder is private from the helper.
    static let settingsFilesPrivate = SettingsFilesState(
      home: SettingsFilesRow(
        isPrivate: true,
        title: "Your home folder is private from the helper",
        detail: "Agents still open your builds: Backstage copies them in first",
        button: "Undo…",
        heldButton: "Make Private",
        canRun: true
      )
    )

    /// Your files: the helper can open six of the person's folders, and Make Private is offered.
    static let settingsFilesOpen = SettingsFilesState(
      home: SettingsFilesRow(
        isPrivate: false,
        title: "The helper can open 6 of your folders",
        detail: "Such as dev and .config",
        button: "Make Private",
        canRun: true
      )
    )

    /// Your files: Make Private runs, a spinner in its button's place.
    static let settingsFilesWorking: SettingsFilesState = {
      var state = settingsFilesOpen
      state.home?.canRun = false
      state.home?.isWorking = true
      return state
    }()

    /// Your files: Backstage couldn't read how the home folder stands, so its row doesn't show, only why.
    static let settingsFilesUnread = SettingsFilesState(
      home: nil,
      status: SettingsNote(text: "Backstage couldn't read your home folder's permissions.", kind: .problem)
    )

    /// Your files: making the home folder private failed, saying the Terminal line that does it by hand.
    static let settingsFilesFailed: SettingsFilesState = {
      var state = settingsFilesOpen
      state.status = SettingsNote(
        text:
          "Backstage couldn't make your home folder private. In Terminal, run: chmod +a# 0 \"user:backstage deny list,search\" ~",
        kind: .problem
      )
      return state
    }()

    /// The Privacy page with the home folder open to the helper.
    @MainActor static let settingsHelperHomeOpen: SettingsState = {
      var state = selecting(.privacy)
      state.privacy = settingsFilesOpen
      return state
    }()

    /// The Privacy page after making the home folder private failed.
    @MainActor static let settingsHelperHomeFailed: SettingsState = {
      var state = selecting(.privacy)
      state.privacy = settingsFilesFailed
      return state
    }()

    /// The Privacy page when Backstage couldn't read the person's files.
    @MainActor static let settingsPrivacyUnread: SettingsState = {
      var state = selecting(.privacy)
      state.privacy = settingsFilesUnread
      return state
    }()

    /// Undo… asked: Keep Private is the default.
    @MainActor static let settingsOpenHome: SettingsState = {
      var state = selecting(.privacy)
      state.alert = AlertCardState(
        title: "Let the helper open your home folder again?",
        message: "Agents working in the helper could read the folders you made, such as your projects.",
        buttons: [
          AlertCardButton(id: .cancel, title: "Keep Private", role: .safeCancel),
          AlertCardButton(id: .confirm, title: "Let It Open", role: .destructive),
        ]
      )
      return state
    }()
  }
#endif
