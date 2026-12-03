package org.plentysoftware.files.fragments

import android.content.Context
import android.util.AttributeSet
import android.widget.RelativeLayout
import org.fossify.commons.extensions.*
import org.fossify.commons.helpers.VIEW_TYPE_LIST
import org.fossify.commons.models.FileDirItem
import org.fossify.commons.views.MyFloatingActionButton
import org.plentysoftware.files.R
import org.plentysoftware.files.activities.MainActivity
import org.plentysoftware.files.activities.SimpleActivity
import org.plentysoftware.files.databinding.ItemsFragmentBinding
import org.plentysoftware.files.databinding.RecentsFragmentBinding
import org.plentysoftware.files.databinding.StorageFragmentBinding
import org.plentysoftware.files.extensions.isPathOnRoot
import org.plentysoftware.files.extensions.tryOpenPathIntent
import org.plentysoftware.files.helpers.RootHelpers

abstract class MyViewPagerFragment<BINDING : MyViewPagerFragment.InnerBinding>(context: Context, attributeSet: AttributeSet) :
    RelativeLayout(context, attributeSet) {
    protected var activity: SimpleActivity? = null
    protected var currentViewType = VIEW_TYPE_LIST

    var currentPath = ""
    var isGetContentIntent = false
    var isGetRingtonePicker = false
    var isPickMultipleIntent = false
    var wantedMimeTypes = listOf("")
    protected var isCreateDocumentIntent = false
    protected lateinit var innerBinding: BINDING

    protected fun clickedPath(path: String) {
        if (isGetContentIntent || isCreateDocumentIntent) {
            (activity as MainActivity).pickedPath(path)
        } else if (isGetRingtonePicker) {
            if (path.isAudioFast()) {
                (activity as MainActivity).pickedRingtone(path)
            } else {
                activity?.toast(R.string.select_audio_file)
            }
        } else {
            activity?.tryOpenPathIntent(path, false)
        }
    }

    fun updateIsCreateDocumentIntent(isCreateDocumentIntent: Boolean) {
        val iconId = if (isCreateDocumentIntent) {
            R.drawable.ic_check_vector
        } else {
            R.drawable.ic_plus_vector
        }

        this.isCreateDocumentIntent = isCreateDocumentIntent
        val fabIcon = context.resources.getColoredDrawableWithColor(iconId, context.getProperPrimaryColor().getContrastColor())
        innerBinding.itemsFab?.setImageDrawable(fabIcon)
    }

    fun handleFileDeleting(files: ArrayList<FileDirItem>, hasFolder: Boolean) {
        val firstPath = files.firstOrNull()?.path
        if (firstPath == null || firstPath.isEmpty() || context == null) {
            return
        }

        if (context!!.isPathOnRoot(firstPath)) {
            RootHelpers(activity!!).deleteFiles(files)
        } else if (!context!!.isPathOnOTG(firstPath)) {
            // Plenty: into the recycle bin first (30 days), deleted for good only if it can't go there
            val act = activity!!
            org.fossify.commons.helpers.ensureBackgroundThread {
                val failed = org.plentysoftware.files.storage.FileBin.moveToBin(act, files.map { java.io.File(it.path) })
                act.runOnUiThread {
                    org.plentysoftware.files.storage.FileBin.tell(act)
                    if (failed.isNotEmpty()) {
                        val left = files.filter { f -> failed.any { it.absolutePath == f.path } } as java.util.ArrayList<FileDirItem>
                        org.plentysoftware.ui.PlentyDialogs.show(act, act.getString(R.string.f_cant_bin_title), act.getString(R.string.f_cant_bin_body),
                            act.getString(R.string.f_delete_for_good), {
                                act.deleteFiles(left, hasFolder) { ok -> if (!ok) act.runOnUiThread { act.toast(R.string.unknown_error_occurred) } }
                            }, act.getString(R.string.cancel)) 
                    }
                    refreshFragment()
                }
            }
        } else {
            (activity as SimpleActivity).deleteFiles(files, hasFolder) {
                if (!it) {
                    activity!!.runOnUiThread {
                        activity!!.toast(R.string.unknown_error_occurred)
                    }
                }
            }
        }
    }

    protected fun isProperMimeType(wantedMimeType: String, path: String, isDirectory: Boolean): Boolean {
        return if (wantedMimeType.isEmpty() || wantedMimeType == "*/*" || isDirectory) {
            true
        } else {
            val fileMimeType = path.getMimeType()
            if (wantedMimeType.endsWith("/*")) {
                fileMimeType.substringBefore("/").equals(wantedMimeType.substringBefore("/"), true)
            } else {
                fileMimeType.equals(wantedMimeType, true)
            }
        }
    }

    abstract fun setupFragment(activity: SimpleActivity)

    abstract fun onResume(textColor: Int)

    abstract fun refreshFragment()

    abstract fun searchQueryChanged(text: String)

    interface InnerBinding {
        val itemsFab: MyFloatingActionButton?
    }

    class ItemsInnerBinding(val binding: ItemsFragmentBinding) : InnerBinding {
        override val itemsFab: MyFloatingActionButton = binding.itemsFab
    }

    class RecentsInnerBinding(val binding: RecentsFragmentBinding) : InnerBinding {
        override val itemsFab: MyFloatingActionButton? = null
    }

    class StorageInnerBinding(val binding: StorageFragmentBinding) : InnerBinding {
        override val itemsFab: MyFloatingActionButton? = null
    }
}
