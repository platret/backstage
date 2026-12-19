import BackstageCommands
import BackstageService

/// The Privacy page: the home folder is read whenever the page shows and on Check Again; Make Private runs at
/// once and Undo… asks first.
extension SettingsController {
  /// Reads how the home folder stands for the helper. Only the newest reading counts: one a later reading or a
  /// change overtook is dropped, as its answer may be older. One that failed leaves it unknown, saying why.
  ///
  /// - Parameter failure: What a change that failed just said, kept under the section whatever the reading finds;
  ///   nil for none.
  func readFiles(after failure: String? = nil) async {
    files.generation += 1
    let asked = files.generation
    let outcome = await dependencies.commands.run(.homeFiles)
    guard asked == files.generation else { return }
    if let home = HomeFiles.of(outcome) {
      keep(home)
    } else {
      files.home = nil
      files.problem = Words.sentence(outcome.message)
    }
    if let failure { files.problem = failure }
  }

  /// Makes the home folder private from the helper, or opens it again once the person said Let It Open. A failure
  /// can come after the change took, as when the look that proves it fails, so the home folder turns unknown and is
  /// read again, the failure staying under the section.
  ///
  /// - Parameter makePrivate: Whether to make it private.
  func changeHome(makePrivate: Bool) async {
    guard begin() else { return }
    let outcome = await dependencies.commands.run(makePrivate ? .makeHomePrivate : .openHome)
    end()
    if let home = HomeFiles.of(outcome) {
      keep(home)
    } else {
      let failure = Words.sentence(outcome.message)
      files.home = nil
      files.problem = failure
      await readFiles(after: failure)
    }
  }

  /// Starts a change, one at a time, overtaking any reading under way.
  ///
  /// - Returns: Whether it started; not while another runs.
  private func begin() -> Bool {
    guard !files.changing else { return false }
    files.changing = true
    files.generation += 1
    return true
  }

  /// Ends a change, overtaking any reading that started while it ran.
  private func end() {
    files.changing = false
    files.generation += 1
  }

  /// Keeps what a files command said of the home folder.
  ///
  /// - Parameter home: The home folder as it said.
  private func keep(_ home: HomeFiles) {
    files.home = home
    files.problem = nil
  }
}
