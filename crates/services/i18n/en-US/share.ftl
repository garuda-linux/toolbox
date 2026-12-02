# Sharing a text as an encrypted paste: the Diagnostics report or the
# Console's output. $subject is "report" or "output".

share-link-copied = Copied the link to the clipboard.
share-delete-link-copied = Copied the delete link to the clipboard.

# The question before an upload.
share-upload-question =
    { $subject ->
        [report] Upload This Report?
       *[output] Upload This Output?
    }
share-upload-where = The text below goes to bin.garudalinux.org. It is encrypted on this computer, so the server cannot read it, but anyone who has the link can. The server deletes it after one month.
share-upload-check = Check it for anything else you do not want to share. The search marks every match.
share-upload-replaced-none = Nothing in it named you or this computer, as far as the Toolbox can tell.
share-upload-replaced =
    { $count ->
        [one] One value that names you or this computer was replaced, such as the user name, the host name, a serial number or a public address.
       *[other] { $count } values that name you or this computer were replaced, such as the user name, the host name, serial numbers and public addresses.
    }
share-upload-search = Search the text
share-upload-search-hint = Search the text
share-upload-search-clear = Clear the Search
share-upload-search-next = Next Match
share-upload-search-count = { $current } of { $count }
share-upload-text = The text that will be uploaded
share-upload-cancel = Cancel
share-upload-confirm = Upload

# The upload and its link.
share-uploading =
    { $subject ->
        [report] Uploading the report…
       *[output] Uploading the output…
    }
share-copy-link = Copy Link
# The row after an upload.
share-uploaded-short = Uploaded.
share-link-actions = More link actions
share-open-link = Open in Browser
share-copy-delete-link = Copy Delete Link
share-delete-now = Delete Now…
share-hide = Dismiss
share-delete-question =
    { $subject ->
        [report] Delete the Report from the Server?
       *[output] Delete the Output from the Server?
    }
share-delete-detail = Nobody can open the link afterwards, you included. Your browser opens the delete link.
share-delete-cancel = Cancel
share-delete-confirm = Delete

# Why an upload failed. $detail is the system's or the server's words.
share-upload-network = The upload failed. bin.garudalinux.org could not be reached. Check the network connection.
share-upload-refused =
    { $subject ->
        [report] The upload failed. The paste service refused the report, for example because it is too large.
       *[output] The upload failed. The paste service refused the output, for example because it is too large.
    }
share-upload-bad-answer = The upload failed. The paste service sent an answer the Toolbox does not understand.
share-upload-seal =
    { $subject ->
        [report] The upload failed. The report could not be encrypted.
       *[output] The upload failed. The output could not be encrypted.
    }
share-upload-stopped = The upload failed because of an error in Garuda Toolbox. Report it on the forum or the issue tracker.
share-upload-detail = { $problem } ({ $detail })
share-upload-dismiss = Dismiss
