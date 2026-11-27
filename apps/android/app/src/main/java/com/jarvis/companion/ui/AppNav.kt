package com.jarvis.companion.ui

import androidx.compose.foundation.layout.padding
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Article
import androidx.compose.material.icons.filled.Chat
import androidx.compose.material.icons.filled.CheckCircle
import androidx.compose.material.icons.filled.Settings
import androidx.compose.material3.Icon
import androidx.compose.material3.NavigationBar
import androidx.compose.material3.NavigationBarItem
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.lifecycle.viewmodel.compose.viewModel
import androidx.lifecycle.viewmodel.initializer
import androidx.lifecycle.viewmodel.viewModelFactory
import androidx.navigation.NavHostController
import androidx.navigation.compose.NavHost
import androidx.navigation.compose.composable
import androidx.navigation.compose.rememberNavController
import com.jarvis.companion.JarvisApp
import com.jarvis.companion.viewmodel.ChatViewModel
import com.jarvis.companion.viewmodel.NewsViewModel
import com.jarvis.companion.viewmodel.SettingsViewModel
import com.jarvis.companion.viewmodel.TasksViewModel

private data class Destination(
    val route: String,
    val label: String,
    val icon: ImageVector,
)

@Composable
fun AppNav(app: JarvisApp) {
    val navController: NavHostController = rememberNavController()
    var selected by rememberSaveable { mutableStateOf(0) }

    val destinations = listOf(
        Destination("chat", "Chat", Icons.Filled.Chat),
        Destination("tasks", "Tasks", Icons.Filled.CheckCircle),
        Destination("news", "News", Icons.Filled.Article),
        Destination("settings", "Settings", Icons.Filled.Settings),
    )

    Scaffold(
        bottomBar = {
            NavigationBar {
                destinations.forEachIndexed { index, destination ->
                    NavigationBarItem(
                        selected = selected == index,
                        onClick = {
                            selected = index
                            navController.navigate(destination.route) {
                                launchSingleTop = true
                                restoreState = true
                            }
                        },
                        icon = { Icon(destination.icon, contentDescription = null) },
                        label = { Text(destination.label) },
                    )
                }
            }
        },
    ) { padding ->
        NavHost(
            navController = navController,
            startDestination = "chat",
            modifier = Modifier.padding(padding),
        ) {
            composable("chat") {
                ChatScreen(
                    viewModel = viewModel(
                        factory = viewModelFactory {
                            initializer { ChatViewModel(app.repository, app.settingsStore) }
                        },
                    ),
                )
            }
            composable("tasks") {
                TasksScreen(
                    viewModel = viewModel(
                        factory = viewModelFactory {
                            initializer { TasksViewModel(app.repository) }
                        },
                    ),
                )
            }
            composable("news") {
                NewsScreen(
                    viewModel = viewModel(
                        factory = viewModelFactory {
                            initializer { NewsViewModel(app.repository) }
                        },
                    ),
                )
            }
            composable("settings") {
                SettingsScreen(
                    viewModel = viewModel(
                        factory = viewModelFactory {
                            initializer { SettingsViewModel(app.repository, app.settingsStore) }
                        },
                    ),
                )
            }
        }
    }
}
