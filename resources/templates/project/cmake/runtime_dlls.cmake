# Copies beside the executable every DLL it needs that Windows does not supply.
# Run by cmake/mayaflux.cmake with cmake -P:
#
#   ROOTS        the DLLs the executable links
#   SEARCH       further folders their imports are found in
#   DESTINATION  the executable's folder
#
# The imports are followed from the files themselves, because a CMake package
# does not always name what its own DLLs depend on.

cmake_minimum_required(VERSION 3.31...4.3)

set(directories "")
foreach(dll IN LISTS ROOTS)
    cmake_path(GET dll PARENT_PATH directory)
    list(APPEND directories "${directory}")
endforeach()
list(APPEND directories ${SEARCH})
list(REMOVE_DUPLICATES directories)

file(GET_RUNTIME_DEPENDENCIES
    LIBRARIES ${ROOTS}
    DIRECTORIES ${directories}
    PRE_EXCLUDE_REGEXES "^api-ms-" "^ext-ms-"
    POST_EXCLUDE_REGEXES "^[A-Za-z]:[/\\\\][Ww][Ii][Nn][Dd][Oo][Ww][Ss][/\\\\]"
    RESOLVED_DEPENDENCIES_VAR resolved
    UNRESOLVED_DEPENDENCIES_VAR unresolved
    CONFLICTING_DEPENDENCIES_PREFIX conflicting
)

# One name in two folders: take the first, which follows the search order.
foreach(name IN LISTS conflicting_FILENAMES)
    list(GET conflicting_${name} 0 first)
    list(APPEND resolved "${first}")
endforeach()

# One copy per name, the imports before ROOTS: a Debug build links the debug copy of
# some DLLs that MayaFluxLib.dll loads in release. Writing both would fail while the
# program is running.
file(MAKE_DIRECTORY "${DESTINATION}")
set(copied "")
foreach(dll IN LISTS resolved ROOTS)
    cmake_path(GET dll FILENAME name)
    string(TOLOWER "${name}" key)
    if(NOT key IN_LIST copied)
        list(APPEND copied "${key}")
        file(COPY_FILE "${dll}" "${DESTINATION}/${name}" ONLY_IF_DIFFERENT)
    endif()
endforeach()

if(unresolved)
    message(WARNING "These DLLs were not found, so the build folder may not run on its own: ${unresolved}")
endif()
