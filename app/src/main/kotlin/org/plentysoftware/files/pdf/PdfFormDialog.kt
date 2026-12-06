package org.plentysoftware.files.pdf

import android.app.Activity
import androidx.appcompat.app.AlertDialog
import android.text.InputType
import android.view.ViewGroup
import android.widget.CheckBox
import android.widget.EditText
import android.widget.LinearLayout
import android.widget.ScrollView
import android.widget.TextView
import org.plentysoftware.files.R
import org.plentysoftware.files.ui.FilesUi
import org.plentysoftware.ui.PlentyChoice
import org.plentysoftware.ui.PlentyDialogs
import org.plentysoftware.ui.PlentyUi
import org.plentysoftware.ui.choose
import org.plentysoftware.ui.showPlenty
import org.fossify.commons.extensions.getProperTextColor

/** The PDF's own form, as a simple list of questions: type in boxes, tick boxes, pick from lists. */
object PdfFormDialog {
    fun show(activity: Activity, fields: List<PdfDoc.Field>, onDone: (Map<String, String>, Boolean) -> Unit) {
        val dp = { v: Int -> PlentyUi.dp(activity, v) }
        val text = activity.getProperTextColor()
        val values = LinkedHashMap<String, String>()
        val box = LinearLayout(activity).apply {
            orientation = LinearLayout.VERTICAL
            setPadding(dp(24), dp(4), dp(24), dp(8))
        }
        for (f in fields.filter { !it.readOnly }) {
            when (f.kind) {
                "check" -> box.addView(CheckBox(activity).apply {
                    this.text = f.label
                    isChecked = f.value.isNotEmpty()
                    setTextColor(text)
                    minHeight = dp(48)
                    setOnCheckedChangeListener { _, on -> values[f.name] = if (on) "yes" else "" }
                })
                "choice" -> {
                    box.addView(PlentyUi.text(activity, f.label, 0.82f, FilesUi.muted(activity)).apply { setPadding(0, dp(10), 0, 0) })
                    val pick = PlentyUi.text(activity, f.value.ifEmpty { activity.getString(R.string.pdf_form_choose) }, 1f, bold = true).apply {
                        minHeight = dp(44)
                        gravity = android.view.Gravity.CENTER_VERTICAL
                        background = FilesUi.ripple(activity)
                    }
                    pick.setOnClickListener {
                        PlentyDialogs.choose(activity, f.label, null, f.options.map { o ->
                            PlentyChoice(o) {
                                values[f.name] = o
                                (pick as TextView).text = o
                            }
                        })
                    }
                    box.addView(pick)
                }
                else -> {
                    box.addView(PlentyUi.text(activity, f.label, 0.82f, FilesUi.muted(activity)).apply { setPadding(0, dp(10), 0, 0) })
                    box.addView(EditText(activity).apply {
                        setText(f.value)
                        setTextColor(text)
                        inputType = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_FLAG_CAP_SENTENCES
                        contentDescription = f.label
                        addTextChangedListener(object : android.text.TextWatcher {
                            override fun beforeTextChanged(s: CharSequence?, a: Int, b: Int, c: Int) {}
                            override fun onTextChanged(s: CharSequence?, a: Int, b: Int, c: Int) {}
                            override fun afterTextChanged(s: android.text.Editable?) {
                                values[f.name] = s?.toString() ?: ""
                            }
                        })
                    }, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT))
                }
            }
        }
        val flatten = CheckBox(activity).apply {
            this.text = activity.getString(R.string.pdf_form_flatten)
            setTextColor(text)
            minHeight = dp(48)
        }
        box.addView(flatten, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT).apply { topMargin = dp(12) })
        org.plentysoftware.ui.PlentyAlertBuilder(activity).setTitle(R.string.pdf_form).setView(ScrollView(activity).apply { addView(box) })
            .setPositiveButton(R.string.pdf_done) { _, _ -> if (values.isNotEmpty() || flatten.isChecked) onDone(values, flatten.isChecked) }
            .setNegativeButton(R.string.cancel, null)
            .showPlenty(activity)
    }
}
